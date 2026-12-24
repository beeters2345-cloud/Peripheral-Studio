//! Regression protection: what the app sends and renders today, recorded before the driver
//! refactoring (Phase 2, stage 0). A change of one byte or one colour fails these tests.
//!
//! The recordings are of our own output, so they prove "unchanged", not "correct": the drivers'
//! own tests check bytes against captures and documentation. To accept an intended change, run
//! the test with `PS_BLESS=1` and review the diff of `tests/golden/`.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ps_core::{Layout, Result, Rgb};
use ps_rgb::{Effect, Engine, Layer, Scene};

fn check(name: &str, text: &str, same: impl Fn(&str, &str) -> bool) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name);
    if std::env::var_os("PS_BLESS").is_some() {
        std::fs::write(&path, text).expect("write recording");
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).replace("\r\n", "\n");
    let (w, t): (Vec<_>, Vec<_>) = (want.lines().collect(), text.lines().collect());
    for (i, (a, b)) in w.iter().zip(&t).enumerate() {
        assert!(same(a, b), "{name} line {}:\n  recorded {a}\n  now      {b}", i + 1);
    }
    assert_eq!(w.len(), t.len(), "{name}: number of lines");
}

fn exact(a: &str, b: &str) -> bool {
    a == b
}

fn fnv(data: &[Vec<u8>]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for r in data {
        for b in r.iter().chain(std::iter::once(&0xFE)) {
            h = (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

fn hex(r: &[u8]) -> String {
    let end = r.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1);
    let mut s = format!("[{}] ", r.len());
    for b in &r[..end] {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Records every report and answers like a device that accepts everything.
#[derive(Clone, Default)]
struct Wire(Arc<Mutex<Vec<Vec<u8>>>>);

impl Wire {
    fn push(&self, r: &[u8]) -> Result<()> {
        self.0.lock().unwrap().push(r.to_vec());
        Ok(())
    }
    /// Razer: the request comes back with status 02 (success).
    fn echo(&self, buf: &mut [u8]) -> Result<usize> {
        let l = self.0.lock().unwrap();
        let last = l.last().expect("a request first");
        buf[..last.len()].copy_from_slice(last);
        buf[1] = 0x02;
        Ok(last.len())
    }
    fn take(&self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

impl bloody::Io for Wire {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        self.push(r)
    }
}
impl aula_sonix::device::Io for Wire {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        self.push(r)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        buf.fill(0);
        Ok(buf.len())
    }
}
impl razer_chroma::Io for Wire {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        self.push(r)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.echo(buf)
    }
}
impl razer_naga_pro::Io for Wire {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        self.push(r)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        self.echo(buf)
    }
}

/// Distinct colours for every slot and frame.
fn colours(n: usize, frame: usize) -> Vec<[u8; 3]> {
    (0..n).map(|i| [(i * 7 + frame * 31) as u8, (i * 13 + frame * 17 + 5) as u8, (i * 29 + frame * 3 + 11) as u8]).collect()
}

fn as_rgb(c: &[[u8; 3]]) -> Vec<Rgb> {
    c.iter().map(|[r, g, b]| Rgb::new(*r, *g, *b)).collect()
}

/// Ids present when the recording was made. Later corrections and additions have their own tests.
fn recorded_ids(name: &str) -> Option<Vec<String>> {
    if std::env::var_os("PS_BLESS").is_some() {
        return None;
    }
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name);
    Some(std::fs::read_to_string(p).ok()?.lines().filter_map(|l| l.split(' ').next()).map(str::to_string).collect())
}

/// Definitions corrected on purpose in stage 3 (two sources agree on the new grid).
const CORRECTED: &[&str] = &[
    "razer-basilisk-v3-35k",
    "razer-basilisk-v3-pro-35k-phantom-green-edition",
    "razer-huntsman-v3-pro-tkl-white",
    "razer-mamba-wireless",
    "razer-mouse-dock-pro",
    "razer-naga-v2-pro",
];

#[test]
fn bytes_of_every_shared_driver_are_unchanged() {
    let file = "shared-driver-bytes.txt";
    let ids = recorded_ids(file);
    let mut out = String::new();
    for def in ps_devices::all() {
        if ids.as_ref().is_some_and(|i| !i.contains(&def.id)) || CORRECTED.contains(&def.id.as_str()) {
            continue;
        }
        let w = Wire::default();
        if let Some(p) = def.razer().filter(|p| p.frame != ps_devices::RazerFrame::None && def.controllable()) {
            let mut r = razer_chroma::Razer::new(w.clone(), p.clone(), razer_chroma::Timing::instant());
            r.firmware().unwrap();
            for f in 0..2 {
                r.frame(&colours(r.leds(), f)).unwrap();
            }
        } else if let Some(p) = def.bloody().filter(|_| def.soft_lighting()) {
            let mut b = bloody::Bloody::new(w.clone(), usize::from(p.leds), Duration::ZERO);
            for f in 0..2 {
                b.frame(&colours(b.leds(), f)).unwrap();
            }
        } else if aula_sonix::is_model(&def.id) {
            let mut s = aula_sonix::Sonix::new(w.clone(), aula_sonix::Timing::instant(), aula_sonix::leds(def)).unwrap();
            s.begin(aula_sonix::protocol::Clock { year: 2026, month: 12, day: 22, hour: 1, minute: 2, second: 3, weekday: 2 }).unwrap();
            for f in 0..2 {
                s.frame(&colours(s.leds().len(), f)).unwrap();
            }
        } else {
            continue;
        }
        let sent = w.take();
        let _ = writeln!(out, "{} reports={} fnv={:016x}", def.id, sent.len(), fnv(&sent));
    }
    if CORRECTED.is_empty() {
        check(file, &out, exact);
    } else {
        let want = std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(file)).unwrap();
        let want: Vec<&str> = want.lines().filter(|l| !CORRECTED.contains(&l.split(' ').next().unwrap())).collect();
        assert_eq!(want, out.lines().collect::<Vec<_>>());
    }
}

#[test]
fn bytes_of_the_verified_devices_are_unchanged() {
    let mut out = String::new();
    // Razer Naga Pro: identity, mode switch, two frames.
    let w = Wire::default();
    let mut n = razer_naga_pro::Naga::new(w.clone(), razer_naga_pro::Timing::instant());
    n.firmware().unwrap();
    n.frame([[255, 0, 0], [0, 255, 0], [0, 0, 255]]).unwrap();
    n.frame([[1, 2, 3], [4, 5, 6], [7, 8, 9]]).unwrap();
    for r in w.take() {
        let _ = writeln!(out, "naga {}", hex(&r));
    }
    // AULA F75: live mode in, frame, live mode out.
    let io = F75Wire { w: w.clone(), stored: std::collections::HashMap::new() };
    let mut k = aula_f75::live::LiveKeyboard::open_verified(io, aula_f75::device::Timing::instant(), &[0x010B]).unwrap();
    k.stream(&as_rgb(&colours(126, 0))).unwrap();
    for r in w.take() {
        let _ = writeln!(out, "aula-live {}", hex(&r));
    }
    // ASUS TUF A14: every level, and the keyboard's own breathing.
    use asus_tuf_a14::acpi::{Mode, Speed};
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut b = asus_tuf_a14::Backlight::with_interval(AcpiWire { log: log.clone(), level: 1 }, Duration::ZERO);
    b.probe().unwrap();
    b.ensure_mode(Mode::Static, Speed::Normal).unwrap();
    for l in [3, 0, 2, 2] {
        b.set_level(l).unwrap();
    }
    b.ensure_mode(Mode::Breathe, Speed::Slow).unwrap();
    for l in log.lock().unwrap().iter() {
        let _ = writeln!(out, "asus {l}");
    }
    check("verified-device-bytes.txt", &out, exact);
}

/// Enough of an AULA tri-mode keyboard to pass the identity check (an F87 Pro).
struct F75Wire {
    w: Wire,
    stored: std::collections::HashMap<u8, Vec<u8>>,
}
impl aula_f75::device::FeatureIo for F75Wire {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        self.stored.insert(0, r.to_vec());
        self.w.push(r)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        let q = &self.stored[&0];
        buf.fill(0);
        buf[..8].copy_from_slice(&q[..8]);
        buf[8..14].copy_from_slice(&[0x03, 0, 0, 0, 0x01, 0x0B]);
        Ok(buf.len())
    }
}

struct AcpiWire {
    log: Arc<Mutex<Vec<String>>>,
    level: u32,
}
impl asus_tuf_a14::acpi::Acpi for AcpiWire {
    fn call(&mut self, method: u32, args: &[u8]) -> Result<u32> {
        use asus_tuf_a14::acpi::{METHOD_DEVS, PRESENCE, TUF_KB_BRIGHTNESS};
        self.log.lock().unwrap().push(hex(&asus_tuf_a14::acpi::request(method, args)));
        if method == METHOD_DEVS {
            if args[..4] == TUF_KB_BRIGHTNESS.to_le_bytes() {
                self.level = u32::from_le_bytes(args[4..8].try_into().unwrap()) & 0x7F;
            }
            return Ok(1);
        }
        Ok(PRESENCE | self.level)
    }
}

fn effects() -> Vec<(&'static str, Effect)> {
    [
        ("static", r##"{"type":"static","color":"#4080ff"}"##),
        ("breathing", r##"{"type":"breathing","colors":["#ff0000","#00ff40"],"speed":0.5}"##),
        ("spectrum", r##"{"type":"spectrum","speed":0.4}"##),
        ("wave", r##"{"type":"wave","colors":[],"speed":0.5,"direction":"right","width":1.0}"##),
        ("wave-out", r##"{"type":"wave","colors":["#ff0000","#0000ff"],"speed":0.7,"direction":"out","width":0.6}"##),
        ("gradient", r##"{"type":"gradient","colors":["#ff8800","#0044ff"],"direction":"down"}"##),
        ("reactive", r##"{"type":"reactive","color":"#ffffff","duration":0.8}"##),
        ("ripple", r##"{"type":"ripple","color":"#00ffff","speed":0.5,"width":0.2}"##),
        ("starlight", r##"{"type":"starlight","colors":["#ffffff","#ff00ff"],"density":0.4,"speed":0.5}"##),
        ("fire", r##"{"type":"fire","speed":0.5,"intensity":0.8}"##),
        ("wheel", r##"{"type":"wheel","colors":[],"speed":0.5,"rotation":"clockwise"}"##),
        ("rain", r##"{"type":"rain","colors":["#00aaff"],"speed":0.5,"density":0.5}"##),
        ("snake", r##"{"type":"snake","colors":["#00ff00"],"speed":0.5,"length":0.3}"##),
        ("keyframes", r##"{"type":"keyframes","keys":[{"at":0.0,"level":0.0},{"at":1.0,"level":1.0}],"duration":2.0,"speed":1.0}"##),
        ("audio", r##"{"type":"audio","colors":["#00ff00","#ff0000"],"sensitivity":1.5}"##),
    ]
    .into_iter()
    .map(|(n, j)| (n, serde_json::from_str(j).unwrap_or_else(|e| panic!("{n}: {e}"))))
    .collect()
}

fn scene(e: Effect) -> Scene {
    Scene { layers: vec![Layer { id: "l".into(), name: "l".into(), visible: true, opacity: 1.0, blend: Default::default(), effect: e, mask: None, group: None }], brightness: 0.9, ..Scene::default() }
}

/// Colour strings compare with one step of tolerance: the C math library differs between systems.
fn near(a: &str, b: &str) -> bool {
    let (Some((ka, va)), Some((kb, vb))) = (a.rsplit_once(' '), b.rsplit_once(' ')) else { return a == b };
    let bytes = |s: &str| (0..s.len() / 2).map(|i| i32::from(u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap_or(0))).collect::<Vec<_>>();
    let (x, y) = (bytes(va), bytes(vb));
    ka == kb && x.len() == y.len() && x.iter().zip(&y).all(|(p, q)| (p - q).abs() <= 1)
}

#[test]
fn every_effect_renders_as_before() {
    let layouts: Vec<(&str, Layout)> = vec![
        ("f75", aula_f75::layout::layout()),
        ("naga", razer_naga_pro::layout()),
        ("tuf", asus_tuf_a14::layout::layout()),
        ("cobra", ps_devices::layout(ps_devices::get("razer-cobra-pro").unwrap()).unwrap()),
    ];
    let mut out = String::new();
    for (ln, l) in &layouts {
        for (en, e) in effects() {
            let mut eng = Engine::new(l);
            eng.set_audio(0.6);
            let s = scene(e);
            for (i, t) in [0.0f32, 0.35, 1.7].into_iter().enumerate() {
                if i == 1 {
                    let slot = l.leds().next().unwrap().1;
                    eng.hit(slot, 0.2);
                }
                let mut h = String::new();
                for c in eng.render(&s, t) {
                    let _ = write!(h, "{:02x}{:02x}{:02x}", c.r, c.g, c.b);
                }
                let _ = writeln!(out, "{ln} {en} {t} {h}");
            }
        }
    }
    check("effects.txt", &out, near);
}
