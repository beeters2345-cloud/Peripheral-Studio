//! Screen sampling for Ambient Awareness layers.
//!
//! One sampling thread per display, started on demand: a controller asks for a display's latest
//! frame every time it renders an Ambient layer, and the thread stops by itself about two seconds
//! after the last request. With no visible Ambient layer (effect removed, hidden, another effect
//! active, keyboard disconnected) nothing is captured at all. While the display is asleep the
//! duplication is released. Frames stay in memory, are replaced by the next one, and are never
//! stored, sent anywhere or passed to the user interface (only the 126 LED colours are).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ps_capture::sampler::{self, SamplerStats};
use ps_rgb::{AmbientParams, ScreenFrame};
use serde::Serialize;

/// Stop sampling this long after the last request.
const LINGER: Duration = Duration::from_secs(2);

struct Entry {
    latest: Mutex<Option<Arc<ScreenFrame>>>,
    /// Highest rate requested in the current one-second window.
    rate: AtomicU32,
    rate_window: Mutex<Instant>,
    wanted: Mutex<Instant>,
    stats: Mutex<SamplerStats>,
    done: AtomicBool,
}

#[derive(Default)]
pub struct CaptureHub {
    entries: Mutex<HashMap<String, Arc<Entry>>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AmbientStatus {
    /// Display id as requested (`primary` for the automatic choice).
    pub request: String,
    #[serde(flatten)]
    pub stats: SamplerStats,
}

fn key(display: &Option<String>) -> String {
    display.clone().unwrap_or_else(|| "primary".into())
}

impl CaptureHub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The latest frame for an Ambient layer's display; starts or keeps its sampler running.
    pub fn frame(self: &Arc<Self>, p: &AmbientParams) -> Option<Arc<ScreenFrame>> {
        let k = key(&p.display);
        let rate = p.sample_rate();
        let entry = {
            let mut m = self.entries.lock().ok()?;
            match m.get(&k) {
                Some(e) if !e.done.load(Ordering::Relaxed) => e.clone(),
                _ => {
                    let e = Arc::new(Entry {
                        latest: Mutex::new(None),
                        rate: AtomicU32::new(rate),
                        rate_window: Mutex::new(Instant::now()),
                        wanted: Mutex::new(Instant::now()),
                        stats: Mutex::new(SamplerStats::default()),
                        done: AtomicBool::new(false),
                    });
                    m.insert(k.clone(), e.clone());
                    self.spawn(k.clone(), p.display.clone(), e.clone());
                    e
                }
            }
        };
        if let Ok(mut w) = entry.wanted.lock() {
            *w = Instant::now();
        }
        if let Ok(mut win) = entry.rate_window.lock() {
            if win.elapsed() > Duration::from_secs(1) {
                *win = Instant::now();
                entry.rate.store(rate, Ordering::Relaxed);
            } else {
                entry.rate.fetch_max(rate, Ordering::Relaxed);
            }
        }
        entry.latest.lock().ok()?.clone()
    }

    fn spawn(self: &Arc<Self>, k: String, display: Option<String>, e: Arc<Entry>) {
        let hub = self.clone();
        let (k2, e2) = (k.clone(), e.clone());
        let r = std::thread::Builder::new().name(format!("ambient-{k}")).spawn(move || {
            sampler::run(
                display,
                || e.rate.load(Ordering::Relaxed),
                || e.wanted.lock().map(|w| w.elapsed() < LINGER).unwrap_or(false),
                crate::keyinput::display_off,
                |f| {
                    // `None`: capture failed or paused; Ambient layers hold briefly, then fade to black.
                    if let Ok(mut l) = e.latest.lock() {
                        *l = f;
                    }
                },
                &e.stats,
            );
            hub.finished(&k, &e);
            log::info!("ambient sampling of {k} stopped");
        });
        if let Err(err) = r {
            log::warn!("could not start ambient sampling: {err}");
            self.finished(&k2, &e2);
        }
    }

    /// Removes a sampler that ended (a new request starts a fresh one).
    fn finished(&self, k: &str, e: &Arc<Entry>) {
        e.done.store(true, Ordering::Relaxed);
        if let Ok(mut m) = self.entries.lock()
            && m.get(k).is_some_and(|x| Arc::ptr_eq(x, e))
        {
            m.remove(k);
        }
    }

    /// Running samplers and their numbers.
    pub fn status(&self) -> Vec<AmbientStatus> {
        self.entries
            .lock()
            .map(|m| m.iter().map(|(k, e)| AmbientStatus { request: k.clone(), stats: e.stats.lock().map(|s| s.clone()).unwrap_or_default() }).collect())
            .unwrap_or_default()
    }
}
