//! Measures Ambient Awareness screen sampling on this machine. Nothing is sent to any device and
//! nothing is saved: frames are analysed in memory and dropped.
//!
//! `cargo run --release -p ps-capture --example bench -- [seconds per mode] [display id]`
//!
//! Prints, per performance mode: samples per second achieved, new frames, unchanged ticks, the
//! CPU-side cost per sample, presentation-to-analysis latency, this process's CPU use (share of
//! one logical core and of the whole machine) and its working set. GPU use is not measured here;
//! sample it alongside with Windows' "GPU Engine" counters for this process id.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ps_capture::sampler::{run, SamplerStats};

fn main() {
    ps_capture::dpi_aware();
    let args: Vec<String> = std::env::args().collect();
    let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(15);
    let display = args.get(2).cloned();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    println!("pid {}  logical cores {cores}", std::process::id());
    match ps_capture::displays() {
        Ok(d) => {
            for x in d {
                println!("display {} \"{}\" {}x{} at ({},{}) primary={} hdr={} sdr_white={} nits", x.id, x.name, x.width, x.height, x.x, x.y, x.primary, x.hdr, x.sdr_white_nits);
            }
        }
        Err(e) => println!("displays: {e}"),
    }

    let base = ps_capture::process_stats().unwrap_or_default();
    std::thread::sleep(Duration::from_secs(3));
    let idle = ps_capture::process_stats().unwrap_or_default();
    println!("\nbaseline (no capture, 3 s): cpu {:.3}% of one core, working set {:.1} MB", (idle.cpu_seconds - base.cpu_seconds) / 3.0 * 100.0, idle.working_set as f64 / 1048576.0);

    println!("\n{:<10} {:>6} {:>8} {:>7} {:>9} {:>8} {:>9} {:>10} {:>10} {:>9} {:>8}", "mode", "target", "got/s", "new", "unchanged", "similar", "ms/sample", "latency ms", "cpu %core", "cpu %all", "WS MB");
    for (name, hz) in [("eco", 10u32), ("balanced", 24), ("high", 60)] {
        let stats = Arc::new(Mutex::new(SamplerStats::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let published = Arc::new(AtomicU64::new(0));
        let rate = Arc::new(AtomicU32::new(hz));
        let (s2, st2, p2, r2, d2) = (stats.clone(), stop.clone(), published.clone(), rate.clone(), display.clone());
        let h = std::thread::spawn(move || {
            run(d2, || r2.load(Ordering::Relaxed), || !st2.load(Ordering::Relaxed), || false, |f| {
                if f.is_some() {
                    p2.fetch_add(1, Ordering::Relaxed);
                }
            }, &s2)
        });
        // Warm-up (device, duplication, first frame) is excluded from the measurement.
        std::thread::sleep(Duration::from_secs(2));
        let s0 = stats.lock().unwrap().clone();
        let before = ps_capture::process_stats().unwrap_or_default();
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_secs(secs));
        let wall = t0.elapsed().as_secs_f64();
        let after = ps_capture::process_stats().unwrap_or_default();
        let s1 = stats.lock().unwrap().clone();
        stop.store(true, Ordering::Relaxed);
        let _ = h.join();
        let s = s1.clone();
        let (frames, unchanged, similar) = (s1.frames - s0.frames, s1.unchanged - s0.unchanged, s1.similar - s0.similar);
        let ticks = frames + unchanged;
        let cpu = (after.cpu_seconds - before.cpu_seconds) / wall * 100.0;
        println!(
            "{:<10} {:>6} {:>8.1} {:>7} {:>9} {:>8} {:>9.2} {:>10.1} {:>10.2} {:>9.3} {:>8.1}",
            name,
            hz,
            ticks as f64 / wall,
            frames,
            unchanged,
            similar,
            s.sample_ms,
            s.latency_ms,
            cpu,
            cpu / cores,
            after.working_set as f64 / 1048576.0
        );
        if let Some(e) = &s.last_error {
            println!("  last error: {e} ({} errors)", s.errors);
        }
        if let Some(l) = &s.limited_by {
            println!("  rate limited by {l} (effective {:.1}/s)", s.effective_hz);
        }
        if let Some(d) = &s.display {
            println!("  sampled {} ({}x{}, hdr={}, {})", d.id, d.width, d.height, s.hdr, s.method);
        }
        let _ = published.load(Ordering::Relaxed);
    }
    let end = ps_capture::process_stats().unwrap_or_default();
    std::thread::sleep(Duration::from_secs(3));
    let after_idle = ps_capture::process_stats().unwrap_or_default();
    println!("\nafter capture stopped (3 s): cpu {:.3}% of one core, working set {:.1} MB", (after_idle.cpu_seconds - end.cpu_seconds) / 3.0 * 100.0, after_idle.working_set as f64 / 1048576.0);
}
