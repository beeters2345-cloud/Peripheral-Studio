//! The sampling loop shared by the app and the benchmark.
//!
//! * **Polling, not waiting:** at each tick the duplication is asked for the latest frame with a
//!   zero timeout. Frames accumulate in between, so the newest content is always taken and no
//!   time is spent blocked in the driver.
//! * **Free duplicate rejection:** "no new frame" and "only the cursor moved" cost nothing.
//! * **Change detection:** analysed frames that differ by less than one 8-bit step are not
//!   published, so consumers see no work for static screens.
//! * **Adaptive rate:** the loop measures its own cost and slows down when sampling would take
//!   more than a quarter of the interval, and drops to 10 Hz while the whole system is above 90 %
//!   CPU load.
//! * **Suspension:** while `paused()` (display asleep) the duplication is released.
//! * **Loss:** when capture fails or is paused, `publish(None)` is called once, so consumers stop
//!   using the last frame (Ambient holds it briefly, then fades to black) instead of showing a
//!   stale picture indefinitely.
//! * **Black bars** are confirmed over several frames ([`ps_rgb::ambient::BarTracker`]).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ps_rgb::ScreenFrame;
use serde::Serialize;

use crate::{Capture, CaptureError, DisplayInfo, Grab, Image, SystemLoad};

/// Live numbers about one sampler, for the UI and the benchmark.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SamplerStats {
    pub display: Option<DisplayInfo>,
    /// The requested display is not connected; the primary display is used instead.
    pub fallback: bool,
    pub hdr: bool,
    /// Duplication API in use.
    pub method: String,
    /// Requested samples per second.
    pub target_hz: u32,
    /// Samples per second after adaptive limits.
    pub effective_hz: f32,
    /// Why the rate is below the target, if it is.
    pub limited_by: Option<String>,
    /// New desktop frames analysed.
    pub frames: u64,
    /// Ticks with no new desktop frame (free).
    pub unchanged: u64,
    /// Analysed frames not published because nothing visible changed.
    pub similar: u64,
    pub errors: u64,
    pub last_error: Option<String>,
    /// Average CPU-side cost of one sample (GPU wait, readback and analysis), milliseconds.
    pub sample_ms: f32,
    /// Average time from the frame's presentation on screen to its analysis being ready.
    pub latency_ms: f32,
    pub paused: bool,
}

/// Runs until `keep()` returns false. `rate()` is read every tick.
pub fn run(
    display: Option<String>,
    rate: impl Fn() -> u32,
    keep: impl Fn() -> bool,
    paused: impl Fn() -> bool,
    mut publish: impl FnMut(Option<Arc<ScreenFrame>>),
    stats: &Mutex<SamplerStats>,
) {
    crate::lower_thread_priority();
    let mut cap: Option<Capture> = None;
    let mut img = Image::default();
    let mut last: Option<ScreenFrame> = None;
    let mut seq = 0u64;
    let mut load = SystemLoad::default();
    let mut load_at = Instant::now() - Duration::from_secs(10);
    let mut busy = false;
    let mut cost = 0.0f32; // EMA of sample cost, seconds
    let mut fallback_check = Instant::now();
    let mut next = Instant::now();
    let mut bars = ps_rgb::ambient::BarTracker::default();
    // Whether consumers currently hold a frame (so loss is announced once).
    let mut published = false;
    let set = |f: &dyn Fn(&mut SamplerStats)| {
        if let Ok(mut s) = stats.lock() {
            f(&mut s);
        }
    };
    while keep() {
        if paused() {
            if cap.take().is_some() {
                set(&|s| s.paused = true);
            }
            if std::mem::take(&mut published) {
                publish(None);
            }
            std::thread::sleep(Duration::from_millis(500));
            next = Instant::now();
            continue;
        }
        let target = rate().clamp(1, 60);
        if load_at.elapsed() > Duration::from_secs(2) {
            load_at = Instant::now();
            if let Some(l) = load.sample() {
                busy = l > 0.90;
            }
        }
        let mut hz = target as f32;
        let mut why = None;
        if cost > 0.0 && cost * hz > 0.25 {
            hz = (0.25 / cost).max(2.0);
            why = Some("sampling cost".to_string());
        }
        if busy && hz > 10.0 {
            hz = 10.0;
            why = Some("high system load".to_string());
        }
        let interval = Duration::from_secs_f32(1.0 / hz);

        if cap.is_none() {
            let opened = match Capture::open(display.as_deref()) {
                Err(CaptureError::NotFound(_)) if display.is_some() => Capture::open(None).map(|c| (c, true)),
                r => r.map(|c| (c, false)),
            };
            match opened {
                Ok((c, fb)) => {
                    let (info, hdr, method) = (c.info().clone(), c.hdr(), c.method());
                    set(&|s| {
                        s.display = Some(info.clone());
                        s.method = method.to_string();
                        s.fallback = fb;
                        s.hdr = hdr;
                        s.paused = false;
                        s.last_error = None;
                    });
                    fallback_check = Instant::now();
                    cap = Some(c);
                    last = None;
                }
                Err(e) => {
                    let msg = e.to_string();
                    set(&|s| {
                        s.errors += 1;
                        s.last_error = Some(msg.clone());
                    });
                    log::debug!("ambient capture: {msg}");
                    if std::mem::take(&mut published) {
                        publish(None);
                    }
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            }
        }
        // Back on the requested display once it is connected again.
        if display.is_some() && fallback_check.elapsed() > Duration::from_secs(5) && stats.lock().map(|s| s.fallback).unwrap_or(false) {
            fallback_check = Instant::now();
            if crate::displays().map(|d| d.iter().any(|x| Some(&x.id) == display.as_ref())).unwrap_or(false) {
                cap = None;
                continue;
            }
        }

        let now = Instant::now();
        if now < next {
            std::thread::sleep(next - now);
        }
        next = (next + interval).max(Instant::now());
        let t0 = Instant::now();
        let r = cap.as_mut().map(|c| c.grab(0, &mut img));
        match r {
            Some(Ok(Grab::New { age_ms })) => {
                seq += 1;
                let Some(frame) = ScreenFrame::analyze_tracked(img.width, img.height, &img.pixels, seq, &mut bars) else { continue };
                let spent = t0.elapsed().as_secs_f32();
                cost = if cost == 0.0 { spent } else { cost * 0.9 + spent * 0.1 };
                let same = last.as_ref().is_some_and(|l| l.difference(&frame) < 0.5 / 255.0);
                let lat = age_ms.map(|a| a + spent * 1000.0);
                set(&|s| {
                    s.frames += 1;
                    if same {
                        s.similar += 1;
                    }
                    s.sample_ms = cost * 1000.0;
                    if let Some(l) = lat {
                        s.latency_ms = if s.latency_ms == 0.0 { l } else { s.latency_ms * 0.9 + l * 0.1 };
                    }
                    s.target_hz = target;
                    s.effective_hz = hz;
                    s.limited_by = why.clone();
                });
                if !same {
                    let f = Arc::new(frame.clone());
                    last = Some(frame);
                    published = true;
                    publish(Some(f));
                }
            }
            Some(Ok(Grab::Unchanged)) => set(&|s| {
                s.unchanged += 1;
                s.target_hz = target;
                s.effective_hz = hz;
                s.limited_by = why.clone();
            }),
            Some(Err(e)) => {
                let msg = e.to_string();
                set(&|s| {
                    s.errors += 1;
                    s.last_error = Some(msg.clone());
                });
                cap = None;
                // Access lost (secure desktop, mode change) is usually back within a moment;
                // consumers bridge it (Ambient holds the last frame for about a second).
                if !matches!(e, CaptureError::Lost(_)) && std::mem::take(&mut published) {
                    publish(None);
                }
                let pause = if matches!(e, CaptureError::Lost(_)) { 250 } else { 1000 };
                std::thread::sleep(Duration::from_millis(pause));
            }
            None => {}
        }
    }
}
