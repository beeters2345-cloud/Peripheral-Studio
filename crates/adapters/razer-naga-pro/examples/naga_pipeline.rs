//! Reproduces the app's streaming path for the Naga Pro to measure it on hardware: one thread
//! renders a ps-rgb effect every 46 ms (as the app's controller does), another sends each new
//! frame through the adapter (as the app's output loop does). Volatile frames only.
//! Usage: naga_pipeline spectrum|breathing SECONDS [speed] [frame_ms]
use ps_rgb::{Engine, Scene};
use razer_naga_pro::{device::FrameResult, layout, open_verified, protocol::{FRAME_INTERVAL_MS, LEDS}};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let which = a.first().cloned().unwrap_or("spectrum".into());
    let secs: f32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(15.0);
    let speed: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.3);
    let frame_ms: u64 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(FRAME_INTERVAL_MS);
    let effect = match which.as_str() {
        "breathing" => format!(r##"{{"type":"breathing","colors":["#00ff00"],"speed":{speed}}}"##),
        _ => format!(r#"{{"type":"spectrum","speed":{speed}}}"#),
    };
    let scene: Scene = serde_json::from_str(&format!(r#"{{"layers":[{{"id":"l","name":"l","effect":{effect}}}],"brightness":1.0}}"#)).expect("scene");

    let cols: Vec<_> = ps_hid::snapshot().expect("snapshot").into_iter().filter(|c| c.vid == 0x1532 && (c.pid == 0x008F || c.pid == 0x0090)).collect();
    let (n, fw) = open_verified(&cols).expect("identity check");
    let mut n = razer_naga_pro::Naga::new(n.into_io(), razer_naga_pro::Timing { frame_interval: Duration::from_millis(frame_ms), ..Default::default() });
    println!("firmware {fw}; {which} speed {speed} for {secs} s, one frame per {frame_ms} ms");

    let slot: Arc<Mutex<Option<Vec<ps_core::Rgb>>>> = Arc::new(Mutex::new(None));
    let seq = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let render_gaps = Arc::new(Mutex::new(Vec::<f32>::new()));
    let r = {
        let (slot, seq, stop, render_gaps) = (slot.clone(), seq.clone(), stop.clone(), render_gaps.clone());
        std::thread::spawn(move || {
            let mut engine = Engine::new(&layout());
            let ft = Duration::from_millis(frame_ms);
            let start = Instant::now();
            let mut last = Instant::now();
            let no_screens = |_: &ps_rgb::AmbientParams| None;
            while !stop.load(Ordering::Relaxed) {
                let tick = Instant::now();
                render_gaps.lock().unwrap().push(tick.duration_since(last).as_secs_f32() * 1000.0);
                last = tick;
                let f = engine.render_with(&scene, start.elapsed().as_secs_f32(), &no_screens);
                *slot.lock().unwrap() = Some(f);
                seq.fetch_add(1, Ordering::Release);
                let spent = tick.elapsed();
                if spent < ft { std::thread::sleep(ft - spent) }
            }
        })
    };
    let t0 = Instant::now();
    let mut sent_seq = 0;
    let (mut gaps, mut steps, mut too_soon) = (Vec::<f32>::new(), Vec::<i32>::new(), 0);
    let mut errors = 0;
    let mut last_sent: Option<(Instant, [u8; 3])> = None;
    while t0.elapsed().as_secs_f32() < secs {
        let s = seq.load(Ordering::Acquire);
        let Some(f) = slot.lock().unwrap().clone() else { std::thread::sleep(Duration::from_millis(5)); continue };
        if s == sent_seq { std::thread::sleep(Duration::from_millis(1)); continue }
        let mut c = [[0u8; 3]; LEDS];
        for (i, px) in f.iter().take(LEDS).enumerate() { c[i] = [px.r, px.g, px.b] }
        match n.frame(c) {
            Ok(FrameResult::Sent) => {
                let now = Instant::now();
                if let Some((at, prev)) = last_sent {
                    gaps.push(now.duration_since(at).as_secs_f32() * 1000.0);
                    steps.push((0..3).map(|k| (i32::from(c[0][k]) - i32::from(prev[k])).abs()).max().unwrap());
                }
                last_sent = Some((now, c[0]));
                sent_seq = s;
            }
            Ok(FrameResult::Unchanged) => sent_seq = s,
            Ok(FrameResult::TooSoon) => too_soon += 1,
            Err(e) => { errors += 1; if errors < 4 { println!("frame error: {e}") } }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    stop.store(true, Ordering::Relaxed);
    println!("frame errors {errors}");
    let _ = r.join();
    let stat = |v: &mut Vec<f32>| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); format!("min {:.1} median {:.1} p95 {:.1} p99 {:.1} max {:.1} ms (n={})", v[0], v[v.len()/2], v[v.len()*95/100], v[v.len()*99/100], v[v.len()-1], v.len()) };
    println!("render period: {}", stat(&mut render_gaps.lock().unwrap()));
    let slow = gaps.iter().filter(|g| **g > 60.0).count();
    println!("send gap:      {}; gaps > 60 ms: {slow}; waited for 46 ms: {too_soon}", stat(&mut gaps.clone()));
    println!("commands {}, busy replies {}", n.sent, n.busy);
    let mut st = steps.clone(); st.sort();
    println!("largest channel step per frame: median {} p95 {} max {}", st[st.len()/2], st[st.len()*95/100], st[st.len()-1]);
}
