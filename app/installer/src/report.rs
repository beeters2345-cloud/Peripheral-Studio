//! Progress as it really happens: the current stage, the operation, measured amounts (bytes or
//! items) when there are any, a cancel flag and an append-only log. Nothing is estimated here;
//! the window computes elapsed time, speed and the remaining time from these figures.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Default)]
pub struct Snapshot {
    /// All stages of this run, in order (shown as a checklist).
    pub stages: Vec<String>,
    /// Index of the current stage.
    pub stage: usize,
    /// What is happening now, in plain words.
    pub op: String,
    pub done: Option<u64>,
    pub total: Option<u64>,
    /// "bytes" or "items" when `done`/`total` are set.
    pub unit: Option<&'static str>,
    /// Unix milliseconds: start of the run and of the current stage.
    pub started: u64,
    pub stage_started: u64,
    pub cancellable: bool,
    pub cancelled: bool,
    /// Number of log lines so far (the window asks for the text when details are open).
    pub log_len: usize,
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub message: String,
    pub version: String,
    pub location: Option<String>,
    /// What to start for "Open Peripheral Studio" (None after an uninstall or failure).
    pub launch: Option<String>,
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[derive(Clone)]
pub struct Reporter {
    app: Option<AppHandle>,
    snap: Arc<Mutex<Snapshot>>,
    log: Arc<Mutex<Vec<String>>>,
    cancel: Arc<AtomicBool>,
    last_emit: Arc<Mutex<Instant>>,
    t0: Instant,
}

impl Reporter {
    pub fn new(app: Option<AppHandle>, stages: Vec<String>) -> Self {
        let t = now_ms();
        Self {
            app,
            snap: Arc::new(Mutex::new(Snapshot { stages, started: t, stage_started: t, ..Default::default() })),
            log: Arc::new(Mutex::new(Vec::new())),
            cancel: Arc::new(AtomicBool::new(false)),
            last_emit: Arc::new(Mutex::new(Instant::now())),
            t0: Instant::now(),
        }
    }

    fn emit(&self, force: bool) {
        // At most ~12 updates a second: smooth enough, never a flood of events.
        if !force {
            let mut l = self.last_emit.lock().unwrap();
            if l.elapsed().as_millis() < 80 {
                return;
            }
            *l = Instant::now();
        }
        let s = self.snapshot();
        if let Some(app) = &self.app {
            let _ = app.emit("install-progress", s);
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut s = self.snap.lock().unwrap().clone();
        s.log_len = self.log.lock().unwrap().len();
        s.cancelled = self.cancel.load(Ordering::SeqCst);
        s
    }

    /// Adds a stage to the list (stages that turn out to be needed, such as closing the app).
    pub fn insert_stage(&self, label: &str) {
        let mut s = self.snap.lock().unwrap();
        let at = (s.stage + 1).min(s.stages.len());
        s.stages.insert(at, label.to_string());
    }

    /// Moves to the stage named `label` (it must be in the list) and says what happens.
    pub fn stage(&self, label: &str, op: &str, cancellable: bool) {
        {
            let mut s = self.snap.lock().unwrap();
            if let Some(i) = s.stages.iter().position(|x| x == label) {
                s.stage = i;
            }
            s.op = op.to_string();
            s.done = None;
            s.total = None;
            s.unit = None;
            s.cancellable = cancellable;
            s.stage_started = now_ms();
        }
        self.line(&format!("{label}: {op}"));
        self.emit(true);
    }

    pub fn op(&self, op: &str) {
        self.snap.lock().unwrap().op = op.to_string();
        self.line(op);
        self.emit(true);
    }

    pub fn amount(&self, done: u64, total: Option<u64>, unit: &'static str) {
        {
            let mut s = self.snap.lock().unwrap();
            s.done = Some(done);
            s.total = total;
            s.unit = Some(unit);
        }
        self.emit(false);
    }

    #[cfg_attr(windows, allow(dead_code))]
    pub fn cancellable(&self, on: bool) {
        self.snap.lock().unwrap().cancellable = on;
        self.emit(true);
    }

    pub fn line(&self, text: &str) {
        let secs = self.t0.elapsed().as_secs_f32();
        log::info!("{text}");
        let mut l = self.log.lock().unwrap();
        if l.len() < 5000 {
            l.push(format!("[{secs:7.2}s] {text}"));
        }
    }

    pub fn log_text(&self) -> String {
        self.log.lock().unwrap().join("\n")
    }

    pub fn cancel(&self) -> bool {
        let can = self.snap.lock().unwrap().cancellable;
        if can {
            self.cancel.store(true, Ordering::SeqCst);
            self.line("Cancel requested");
            self.emit(true);
        }
        can
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// Fails with "cancelled" when the owner pressed Cancel.
    pub fn check(&self) -> Result<(), String> {
        if self.cancelled() { Err(CANCELLED.into()) } else { Ok(()) }
    }

    pub fn finish(&self, outcome: Outcome) {
        {
            let mut s = self.snap.lock().unwrap();
            s.cancellable = false;
            s.outcome = Some(outcome.clone());
            if outcome.ok {
                s.stage = s.stages.len();
            }
        }
        self.line(&format!("{}: {}", if outcome.ok { "Finished" } else { "Stopped" }, outcome.message));
        self.emit(true);
    }
}

pub const CANCELLED: &str = "Cancelled. Nothing was changed.";
