//! Hardware test through the adapter's allow-list only (keyboard backlight device 0x00050021).
//! Usage: asus_hwtest get | set LEVEL(0-3) | cycle SECONDS_PER_LEVEL | mode static|breathe|strobe [slow|normal|fast]
#[cfg(windows)]
use asus_tuf_a14::acpi::{self, AtkAcpi, TUF_KB_BRIGHTNESS};

#[cfg(not(windows))]
fn main() {
    eprintln!("This diagnostic talks to the Windows ATK ACPI driver and only runs on Windows.");
}

#[cfg(windows)]
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut atk = match AtkAcpi::open() {
        Ok(x) => x,
        Err(e) => { println!("open failed: {e}"); std::process::exit(2) }
    };
    let get = |atk: &mut AtkAcpi| match acpi::device_get(atk, TUF_KB_BRIGHTNESS) {
        Ok(v) => println!("DSTS 0x00050021 = {v:#010X}"),
        Err(e) => println!("DSTS failed: {e}"),
    };
    get(&mut atk);
    match a.first().map(String::as_str) {
        Some("get") | None => {}
        Some("rate") => {
            // Alternating levels every MS milliseconds, each read back: does the keyboard keep up?
            let ms: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(100);
            let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
            let (mut ok, mut bad, mut set_t, mut get_t) = (0, 0, Vec::new(), Vec::new());
            for i in 0..n {
                let l = [3u32, 1, 2, 0][i % 4];
                let t0 = std::time::Instant::now();
                let r = acpi::device_set(&mut atk, TUF_KB_BRIGHTNESS, 0x80 | l);
                set_t.push(t0.elapsed().as_secs_f32() * 1000.0);
                let t1 = std::time::Instant::now();
                let v = acpi::device_get(&mut atk, TUF_KB_BRIGHTNESS).map(|v| v & 0x7F);
                get_t.push(t1.elapsed().as_secs_f32() * 1000.0);
                if r.is_ok() && v.as_ref().ok() == Some(&l) { ok += 1 } else { bad += 1; println!("step {i}: set {l} -> {r:?}, read {v:?}") }
                std::thread::sleep(std::time::Duration::from_millis(ms).saturating_sub(t0.elapsed()));
            }
            let mx = |v: &Vec<f32>| v.iter().cloned().fold(0.0f32, f32::max);
            let md = |v: &mut Vec<f32>| { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] };
            println!("every {ms} ms x{n}: read back ok {ok}, mismatched {bad}; DEVS median {:.2} max {:.2} ms; DSTS median {:.2} max {:.2} ms", md(&mut set_t.clone()), mx(&set_t), md(&mut get_t.clone()), mx(&get_t));
            let _ = acpi::device_set(&mut atk, TUF_KB_BRIGHTNESS, 0x83);
        }
        Some("mode") => {
            let mode = match a.get(1).map(String::as_str) { Some("breathe") => acpi::Mode::Breathe, Some("strobe") => acpi::Mode::Strobe, _ => acpi::Mode::Static };
            let speed = match a.get(2).map(String::as_str) { Some("slow") => acpi::Speed::Slow, Some("fast") => acpi::Speed::Fast, _ => acpi::Speed::Normal };
            println!("DEVS 0x0010005A B3 {mode:?} white {speed:?}: {:?}", acpi::set_mode(&mut atk, mode, speed));
            println!("DSTS 0x0010005A = {:?}", acpi::device_get(&mut atk, acpi::TUF_KB_MODE2).map(|v| format!("{v:#010X}")));
            get(&mut atk);
        }
        Some("set") => {
            let l: u32 = a[1].parse().unwrap();
            assert!(l <= 3);
            println!("DEVS {:#04X}: {:?}", 0x80 | l, acpi::device_set(&mut atk, TUF_KB_BRIGHTNESS, 0x80 | l));
            get(&mut atk);
        }
        Some("cycle") => {
            let secs: f32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(2.0);
            for l in [0u32, 1, 2, 3, 2, 1, 0, 3] {
                let r = acpi::device_set(&mut atk, TUF_KB_BRIGHTNESS, 0x80 | l);
                let t = std::time::Instant::now();
                let mut seen = Vec::new();
                while t.elapsed().as_secs_f32() < secs {
                    let v = acpi::device_get(&mut atk, TUF_KB_BRIGHTNESS).map(|v| v & 0x7F).unwrap_or(99);
                    if seen.last() != Some(&v) { seen.push(v) }
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                println!("set {l}: {r:?}, read back {seen:?}");
            }
            get(&mut atk);
        }
        Some("watch") => {
            let l: u32 = a[1].parse().unwrap();
            assert!(l <= 3);
            println!("DEVS {:#04X}: {:?}", 0x80 | l, acpi::device_set(&mut atk, TUF_KB_BRIGHTNESS, 0x80 | l));
            let t = std::time::Instant::now();
            let mut last = None;
            while t.elapsed().as_secs_f32() < a.get(2).and_then(|s| s.parse().ok()).unwrap_or(20.0) {
                let v = acpi::device_get(&mut atk, TUF_KB_BRIGHTNESS).ok();
                if v != last { println!("{:6.2}s level {:?}", t.elapsed().as_secs_f32(), v.map(|v| v & 0x7F)); last = v; }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
        Some(x) => println!("unknown command {x}"),
    }
}
