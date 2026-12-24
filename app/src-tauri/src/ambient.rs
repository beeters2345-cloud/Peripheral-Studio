//! Screen sampling for Ambient Awareness layers.
//!
//! One sampling thread per display, started on demand: a controller asks for a display's latest
//! frame every time it renders an Ambient layer, and the thread stops by itself about two seconds
//! after the last request. With no visible Ambient layer (effect removed, hidden, another effect
//! active, keyboard disconnected) nothing is captured at all. While the display is asleep the
//! duplication is released. Frames stay in memory, are replaced by the next one, and are never
//! stored, sent anywhere or passed to the user interface (only the 126 LED colours are).
//!
//! **Calibration hold.** While a calibration tool shows a test colour on one zone, its swatch is
//! also on the screen, and Ambient layers would copy it onto other zones (the Naga Pro's scroll
//! wheel turned the test colour while only the side panel was being calibrated). While any
//! device holds the hub, every Ambient layer therefore keeps the screen as it was just before the
//! test started ([`LOOKBACK`] earlier, so the swatch's first frames are not used); other effects
//! keep animating. Releasing the hold returns to the live screen.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ps_capture::sampler::{self, SamplerStats};
use ps_rgb::{AmbientParams, ScreenFrame};
use serde::Serialize;

/// Stop sampling this long after the last request.
const LINGER: Duration = Duration::from_secs(2);
/// A hold uses the screen from at least this long before it started: the test swatch can be on
/// the screen slightly before the device receives the test colour.
pub const LOOKBACK: Duration = Duration::from_millis(400);
/// How much screen history each sampler keeps for a hold.
const HISTORY: Duration = Duration::from_millis(1500);

struct Entry {
    latest: Mutex<Option<Arc<ScreenFrame>>>,
    /// Highest rate requested in the current one-second window.
    rate: AtomicU32,
    rate_window: Mutex<Instant>,
    wanted: Mutex<Instant>,
    stats: Mutex<SamplerStats>,
    done: AtomicBool,
    /// Recent frames with their arrival time, newest last (for a calibration hold).
    recent: Mutex<VecDeque<(Instant, Option<Arc<ScreenFrame>>)>>,
    /// The frame Ambient layers keep during a hold (`Some(None)`: no screen before the hold).
    held: Mutex<Option<Option<Arc<ScreenFrame>>>>,
}

impl Entry {
    fn new(rate: u32) -> Self {
        Self {
            latest: Mutex::new(None),
            rate: AtomicU32::new(rate),
            rate_window: Mutex::new(Instant::now()),
            wanted: Mutex::new(Instant::now()),
            stats: Mutex::new(SamplerStats::default()),
            done: AtomicBool::new(false),
            recent: Mutex::new(VecDeque::new()),
            held: Mutex::new(None),
        }
    }

    /// A new frame from the sampler.
    fn store(&self, f: Option<Arc<ScreenFrame>>, now: Instant) {
        if let Ok(mut r) = self.recent.lock() {
            r.push_back((now, f.clone()));
            while r.front().is_some_and(|(t, _)| now.duration_since(*t) > HISTORY) && r.len() > 1 {
                r.pop_front();
            }
        }
        if let Ok(mut l) = self.latest.lock() {
            *l = f;
        }
    }

    /// The newest frame that arrived at least [`LOOKBACK`] before `since` (else the oldest kept).
    fn before(&self, since: Instant) -> Option<Arc<ScreenFrame>> {
        let r = self.recent.lock().ok()?;
        let cut = since.checked_sub(LOOKBACK).unwrap_or(since);
        r.iter().rev().find(|(t, _)| *t <= cut).or_else(|| r.front()).and_then(|(_, f)| f.clone())
    }

    /// What an Ambient layer sees now: the live frame, or the held one during a hold.
    fn current(&self, hold: Option<Instant>) -> Option<Arc<ScreenFrame>> {
        let mut held = self.held.lock().ok()?;
        match hold {
            None => {
                *held = None;
                self.latest.lock().ok()?.clone()
            }
            Some(since) => held.get_or_insert_with(|| self.before(since)).clone(),
        }
    }
}

#[derive(Default)]
pub struct CaptureHub {
    entries: Mutex<HashMap<String, Arc<Entry>>>,
    /// Devices showing a calibration test colour, and when the first of them started.
    holders: Mutex<(HashSet<String>, Option<Instant>)>,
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
                    let e = Arc::new(Entry::new(rate));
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
        entry.current(self.hold_since())
    }

    /// A device starts (`true`) or stops showing a calibration test colour. See the module notes.
    pub fn hold(&self, device: &str, on: bool) {
        let Ok(mut h) = self.holders.lock() else { return };
        let changed = if on { h.0.insert(device.to_string()) } else { h.0.remove(device) };
        if h.0.is_empty() {
            h.1 = None;
        } else if h.1.is_none() {
            h.1 = Some(Instant::now());
        }
        if changed {
            log::info!("ambient screen input {} ({device})", if h.1.is_some() { "held for calibration" } else { "live again" });
        }
    }

    fn hold_since(&self) -> Option<Instant> {
        self.holders.lock().ok().and_then(|h| h.1)
    }

    /// Tests: `f` is what this display shows, without capturing any screen.
    #[cfg(any(test, feature = "simulation"))]
    pub fn feed(&self, display: Option<String>, f: ScreenFrame) {
        let mut m = self.entries.lock().unwrap();
        m.entry(key(&display)).or_insert_with(|| Arc::new(Entry::new(30))).store(Some(Arc::new(f)), Instant::now());
    }

    fn spawn(self: &Arc<Self>, k: String, display: Option<String>, e: Arc<Entry>) {
        if cfg!(feature = "simulation") {
            return;
        }
        let hub = self.clone();
        let (k2, e2) = (k.clone(), e.clone());
        let r = std::thread::Builder::new().name(format!("ambient-{k}")).spawn(move || {
            sampler::run(
                display,
                || e.rate.load(Ordering::Relaxed),
                || e.wanted.lock().map(|w| w.elapsed() < LINGER).unwrap_or(false),
                crate::keyinput::display_off,
                // `None`: capture failed or paused; Ambient layers hold briefly, then fade to black.
                |f| e.store(f, Instant::now()),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A small grey screen; the number is its frame sequence, which the tests compare.
    fn frame(n: u8) -> Option<Arc<ScreenFrame>> {
        let px = vec![ps_rgb::Color { r: 0.5, g: 0.5, b: 0.5 }; 16];
        ScreenFrame::analyze(4, 4, &px, u64::from(n)).map(Arc::new)
    }
    fn value(f: Option<Arc<ScreenFrame>>) -> Option<u8> {
        f.map(|f| f.seq as u8)
    }

    #[test]
    fn a_hold_keeps_the_screen_from_before_the_test_swatch() {
        let e = Entry::new(30);
        let t0 = Instant::now();
        e.store(frame(10), t0);
        e.store(frame(20), t0 + Duration::from_millis(500));
        // The swatch appears just before the device is told (within LOOKBACK).
        e.store(frame(250), t0 + Duration::from_millis(900));
        let since = t0 + Duration::from_millis(1000);
        assert_eq!(value(e.current(Some(since))), Some(20), "the frame from before the swatch");
        // More swatch frames arrive: the held frame does not change.
        e.store(frame(251), t0 + Duration::from_millis(1100));
        assert_eq!(value(e.current(Some(since))), Some(20));
        // Released: live again.
        assert_eq!(value(e.current(None)), Some(251));
    }

    #[test]
    fn a_hold_with_no_earlier_frame_uses_the_oldest_kept() {
        let e = Entry::new(30);
        let t0 = Instant::now();
        e.store(frame(7), t0);
        assert_eq!(value(e.current(Some(t0))), Some(7));
        let none = Entry::new(30);
        assert_eq!(value(none.current(Some(t0))), None);
    }

    #[test]
    fn hold_counts_devices_and_releases_when_the_last_one_stops() {
        let hub = CaptureHub::default();
        assert!(hub.hold_since().is_none());
        hub.hold("naga", true);
        let since = hub.hold_since().expect("held");
        hub.hold("f75", true);
        assert_eq!(hub.hold_since(), Some(since), "a second device keeps the first start time");
        hub.hold("naga", false);
        assert!(hub.hold_since().is_some(), "still held by the other device");
        hub.hold("f75", false);
        assert!(hub.hold_since().is_none());
        hub.hold("f75", false);
        assert!(hub.hold_since().is_none(), "releasing twice is harmless");
    }

    #[test]
    fn history_is_bounded() {
        let e = Entry::new(30);
        let t0 = Instant::now();
        for i in 0..300u32 {
            e.store(frame((i % 250) as u8), t0 + Duration::from_millis(u64::from(i) * 33));
        }
        let n = e.recent.lock().unwrap().len();
        assert!(n <= 50, "kept {n} frames");
    }
}
