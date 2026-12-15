//! Hardware test through the adapter's allow-list only (volatile frames, read-only queries).
//! Usage: naga_hwtest fw | color R G B [seconds] | zones | breathe [seconds] | off
use razer_naga_pro::{device::Timing, open_verified, protocol::LEDS};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cols = ps_hid::snapshot().expect("snapshot");
    let cols: Vec<_> = cols.into_iter().filter(|c| c.vid == 0x1532 && (c.pid == 0x008F || c.pid == 0x0090)).collect();
    let (mut n, fw) = match open_verified(&cols) {
        Ok(x) => x,
        Err(e) => { println!("identity check failed: {e}"); std::process::exit(2) }
    };
    println!("firmware {fw}");
    let _ = Timing::default();
    let hold = |n: &mut razer_naga_pro::Naga<ps_hid::FeatureChannel>, f: &dyn Fn(f32) -> [[u8; 3]; LEDS], secs: f32| {
        let t = Instant::now();
        let (mut sent, mut errs) = (0, 0);
        let mut durs: Vec<f32> = Vec::new();
        let mut last_sent: Option<Instant> = None;
        let mut gaps: Vec<f32> = Vec::new();
        while t.elapsed().as_secs_f32() < secs {
            let t0 = Instant::now();
            let r = n.frame(f(t.elapsed().as_secs_f32()));
            if matches!(r, Ok(razer_naga_pro::device::FrameResult::Sent)) {
                durs.push(t0.elapsed().as_secs_f32() * 1000.0);
                if let Some(l) = last_sent { gaps.push(t0.duration_since(l).as_secs_f32() * 1000.0) }
                last_sent = Some(t0);
            }
            match r {
                Ok(razer_naga_pro::device::FrameResult::Sent) => sent += 1,
                Ok(_) => {}
                Err(e) => { errs += 1; if errs < 4 { println!("frame error: {e}") } }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("frames sent {sent}, errors {errs}");
        let stat = |v: &mut Vec<f32>| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); if v.is_empty() { return String::new() } format!("min {:.1} median {:.1} p95 {:.1} max {:.1} ms", v[0], v[v.len()/2], v[v.len()*95/100], v[v.len()-1]) };
        println!("transaction time: {}", stat(&mut durs));
        println!("gap between frames: {}", stat(&mut gaps));
    };
    match a.first().map(String::as_str) {
        Some("fw") | None => {}
        Some("color") => {
            let c = [a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap()];
            let secs = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(3.0);
            hold(&mut n, &|_| [c; LEDS], secs);
        }
        Some("zones") => hold(&mut n, &|_| [[255, 0, 0], [0, 255, 0], [0, 0, 255]], a.get(1).and_then(|s| s.parse().ok()).unwrap_or(4.0)),
        Some("breathe") => {
            let secs = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(6.0);
            hold(&mut n, &|t| { let v = (((t * std::f32::consts::PI / 1.5).sin() * 0.5 + 0.5) * 255.0) as u8; [[0, v, 0]; LEDS] }, secs);
        }
        Some("off") => hold(&mut n, &|_| [[0, 0, 0]; LEDS], 1.0),
        Some(x) => println!("unknown command {x}"),
    }
}
