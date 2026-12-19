//! Frame pacing of the F75 Max output, before and after the 2026-12-19 fix, on a simulated link.
//!
//!     cargo run --release -p aula-sonix --example pacing [-- <ms per report>]
//!
//! The driver code is the real one (`Sonix` with the reference driver's timings); only the USB
//! transport is simulated: every feature report (set or get) takes `<ms per report>` (default 2).
//! A renderer publishes a new frame every 50 ms, as the app's controller does for this keyboard,
//! and an output loop consumes the newest one, as the app's output thread does:
//!
//! * before: a frame refused because the previous one ended less than 50 ms ago was treated as
//!   sent and dropped (the driver also measured the 50 ms from the end of the previous frame);
//! * after: the driver paces start to start, and a refused frame is kept and sent once due.
//!
//! This measures delivery cadence only. It is not a hardware measurement.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aula_sonix::device::{FrameResult, Io, Sonix, Timing};
use aula_sonix::protocol::Clock;

struct SlowLink(Duration);

impl Io for SlowLink {
    fn set_feature(&mut self, _r: &[u8]) -> ps_core::Result<()> {
        std::thread::sleep(self.0);
        Ok(())
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> ps_core::Result<usize> {
        std::thread::sleep(self.0);
        buf.fill(0);
        Ok(buf.len())
    }
}

const RENDER: Duration = Duration::from_millis(50);
const RUN: Duration = Duration::from_secs(6);

fn run(before: bool, link: Duration) -> (usize, Vec<f32>, f32) {
    let latest: Arc<Mutex<Vec<[u8; 3]>>> = Arc::new(Mutex::new(vec![[0; 3]; 80]));
    let seq = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let renderer = {
        let (latest, seq, stop) = (latest.clone(), seq.clone(), stop.clone());
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let mut n = 0u64;
            while !stop.load(Ordering::Relaxed) {
                n += 1;
                // A moving rainbow: every frame differs.
                let v = (n % 255) as u8;
                *latest.lock().unwrap() = (0..80).map(|i| [v, (i * 3) as u8, 255 - v]).collect();
                seq.store(n, Ordering::Relaxed);
                let next = t0 + RENDER * n as u32;
                if let Some(d) = next.checked_duration_since(Instant::now()) {
                    std::thread::sleep(d);
                }
            }
        })
    };
    let mut s = Sonix::new(SlowLink(link), Timing::default(), (0..80).collect()).unwrap();
    s.begin(Clock { year: 2026, month: 12, day: 19, hour: 12, minute: 0, second: 0, weekday: 6 }).unwrap();
    let mut sent_seq = 0;
    let mut last_end: Option<Instant> = None;
    let mut starts: Vec<Instant> = Vec::new();
    let mut tx = Vec::new();
    let t_end = Instant::now() + RUN;
    while Instant::now() < t_end {
        let n = seq.load(Ordering::Relaxed);
        if n == sent_seq {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        let frame = latest.lock().unwrap().clone();
        if before && last_end.is_some_and(|e| e.elapsed() < Timing::default().frame_interval) {
            // The old driver refused it and the loop marked it as sent.
            sent_seq = n;
        } else {
            let t0 = Instant::now();
            match s.frame(&frame).unwrap() {
                FrameResult::Sent => {
                    starts.push(t0);
                    tx.push(t0.elapsed().as_secs_f32() * 1000.0);
                    last_end = Some(Instant::now());
                    sent_seq = n;
                }
                FrameResult::Unchanged => sent_seq = n,
                FrameResult::TooSoon => {}
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    stop.store(true, Ordering::Relaxed);
    renderer.join().unwrap();
    let gaps: Vec<f32> = starts.windows(2).map(|w| (w[1] - w[0]).as_secs_f32() * 1000.0).collect();
    let tx_med = median(&mut tx.clone());
    (starts.len(), gaps, tx_med)
}

fn median(v: &mut [f32]) -> f32 {
    v.sort_by(f32::total_cmp);
    if v.is_empty() { 0.0 } else { v[v.len() / 2] }
}

fn main() {
    let ms: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(2);
    let link = Duration::from_millis(ms);
    println!("simulated link: {ms} ms per feature report; renderer: one new frame every 50 ms; {} s each", RUN.as_secs());
    for (name, before) in [("before", true), ("after", false)] {
        let (n, mut gaps, tx) = run(before, link);
        let fps = n as f32 / RUN.as_secs_f32();
        let mut g = gaps.clone();
        let med = median(&mut g);
        gaps.sort_by(f32::total_cmp);
        let p95 = gaps.get(((gaps.len().max(1) - 1) as f32 * 0.95) as usize).copied().unwrap_or(0.0);
        let min = gaps.first().copied().unwrap_or(0.0);
        let max = gaps.last().copied().unwrap_or(0.0);
        println!(
            "{name:>6}: {fps:5.1} frames/s delivered of 20.0 rendered | gap between frames: median {med:.0} ms, min {min:.0}, p95 {p95:.0}, max {max:.0} | write {tx:.0} ms"
        );
    }
}
