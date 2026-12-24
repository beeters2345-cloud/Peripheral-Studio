//! Pretend devices behind the real output loops (measurement builds, see `simulation.rs`).
use std::sync::Arc;
use std::time::Duration;

use aula_f75::protocol as p;
use ps_core::{Connection, DeviceInfo, DeviceKind, Error, Identity, LightingModel, Result};
use ps_hid::HidIo;
use ps_rgb::{Color, Effect, Layer, Scene, ScreenFrame};
use tauri::{AppHandle, Emitter};

use crate::host::{Event, Host};
use crate::lighting::{Lighting, Target};

/// Models whose driver needs no answer from the device, because [`Sink`] gives none.
const DIRECT: [&str; 2] = ["corsair-k70-rgb-mk-2", "asus-rog-strix-scope"];

/// Takes every report and answers nothing. One report takes a millisecond, as over USB.
struct Sink;

impl HidIo for Sink {
    fn set_feature(&mut self, _: &[u8]) -> Result<()> {
        std::thread::sleep(Duration::from_millis(1));
        Ok(())
    }
    fn get_feature(&mut self, b: &mut [u8]) -> Result<usize> {
        Ok(b.len())
    }
    fn write(&mut self, _: &[u8]) -> Result<()> {
        std::thread::sleep(Duration::from_millis(1));
        Ok(())
    }
    fn read(&mut self, _: &mut [u8], _: Duration) -> Result<usize> {
        Ok(0)
    }
}

/// The F75's simulator without the log it keeps for tests.
struct Keyboard(aula_f75::sim::SimKeyboard);

impl aula_f75::device::FeatureIo for Keyboard {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        std::thread::sleep(Duration::from_millis(1));
        self.0.log.clear();
        self.0.live.clear();
        self.0.set_feature(r)
    }
    fn get_feature(&mut self, b: &mut [u8]) -> Result<usize> {
        self.0.get_feature(b)
    }
}

struct Mouse(razer_naga_pro::sim::SimNaga);

impl razer_naga_pro::Io for Mouse {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        self.0.received.clear();
        self.0.set_feature(r)
    }
    fn get_feature(&mut self, b: &mut [u8]) -> Result<usize> {
        self.0.get_feature(b)
    }
}

pub fn host(app: AppHandle) -> Host {
    Host {
        emit: Box::new(move |e| {
            let _ = match e {
                Event::Status(s) => app.emit("output-status", s),
                Event::Frame(f) => app.emit("rgb-frame", f),
            };
        }),
        f75: Box::new(|_| {
            let mut led = p::LedBlock([0; p::LED_LEN]);
            led.0[p::LED_LEN - 2..].copy_from_slice(&p::SIGNATURE);
            led.set_effect(5);
            let k = aula_f75::sim::SimKeyboard::new(&led.0, &[0; p::PALETTE_LEN], &[0; p::PERKEY_LEN]);
            aula_f75::F75::open_verified(Box::new(Keyboard(k)) as Box<dyn aula_f75::device::FeatureIo>, Default::default())
        }),
        frames: Box::new(|d, o| match d.adapter.as_deref() {
            Some(razer_naga_pro::ADAPTER) => {
                let mut n = razer_naga_pro::Naga::new(Mouse(Default::default()), Default::default());
                n.firmware()?;
                Ok(ps_drivers::existing::naga(n, o.naga_side_lit, ps_hid::bus(&d.id)))
            }
            Some(a) => match ps_devices::get(a).filter(|d| d.direct().is_some()) {
                Some(def) => Ok(Box::new(ps_drivers::direct::Direct::new(def, d.connection, Box::new(Sink))?)),
                None => Err(Error::Hid("not simulated".into())),
            },
            None => Err(Error::Hid("not simulated".into())),
        }),
        asus: Box::new(|| Ok(Box::new(asus_tuf_a14::sim::SimAcpi::new(1)))),
        auto_restore: Box::new(|| true),
        root: ps_profiles::paths::data_root(),
        profiles: ps_profiles::ProfileStore::default_root(),
    }
}

pub fn devices() -> Vec<DeviceInfo> {
    ps_drivers::set_experimental(true);
    let base = |id: &str, name: &str, layout, kind, lighting| {
        let def = ps_devices::get(DIRECT[0]).expect("in the database");
        let c = ps_core::Collection::default();
        let mut d = ps_devices::detection_info(def, id, &c, 1, Connection::Wired, Vec::new());
        d.adapter = Some(id.trim_start_matches("sim:").into());
        d.definition = None;
        d.name = name.into();
        d.kind = kind;
        d.layout = Some(layout);
        d.lighting = Some(lighting);
        d.identity = Identity::Confirmed("simulated".into());
        d
    };
    let mut l = vec![
        base("sim:aula-f75", "F75", aula_f75::layout::layout(), DeviceKind::Keyboard, LightingModel::PerKeyRgb),
        base("sim:razer-naga-pro", "Naga Pro", razer_naga_pro::layout(), DeviceKind::Mouse, LightingModel::ZoneRgb),
    ];
    let mut a = base("sim:asus-tuf-a14", "TUF A14", asus_tuf_a14::layout::layout(), DeviceKind::Keyboard, LightingModel::Monochrome { levels: 4 });
    a.id = asus_tuf_a14::DEVICE_ID.into();
    l.push(a);
    for id in DIRECT {
        let Some(def) = ps_devices::get(id).filter(|d| d.direct().is_some()) else { continue };
        let Some(layout) = ps_devices::layout(def) else { continue };
        let keys = layout.keys.len();
        let keyboard = keys > 20;
        let (kind, lighting) = if keyboard { (DeviceKind::Keyboard, LightingModel::PerKeyRgb) } else { (DeviceKind::Mouse, LightingModel::ZoneRgb) };
        let mut d = base(&format!("sim:{id}"), &def.model, layout, kind, lighting);
        d.definition = Some(id.into());
        l.push(d);
    }
    l
}

pub fn run(svc: &Arc<Lighting>) {
    let ambient = crate::simulation::workload() == "ambient";
    let effect = if ambient { Effect::Ambient(Default::default()) } else { Effect::Wave { colors: Vec::new(), speed: 0.5, direction: ps_rgb::Direction::Right, width: 0.5 } };
    let scene = Scene { layers: vec![Layer { id: "x".into(), name: "x".into(), visible: true, opacity: 1.0, blend: ps_rgb::BlendMode::Normal, effect, mask: None, group: None }], ..Scene::default() };
    let list = devices();
    for d in &list {
        let a = d.adapter.clone().unwrap_or_default();
        let r = svc.set_hardware_output(&a, true).and_then(|_| svc.set_target(&d.id, Target::Scene { scene: scene.clone() }, None).map(|_| ()));
        if let Err(e) = r {
            log::error!("simulation: {a}: {e}");
        }
    }
    if ambient {
        let svc = svc.clone();
        std::thread::spawn(move || {
            for n in 1u64.. {
                let level = 0.5 + 0.5 * (n as f32 / 20.0).sin();
                if let Some(f) = ScreenFrame::analyze(32, 18, &[Color { r: level, g: 0.4, b: 1.0 - level }; 32 * 18], n) {
                    svc.feed_screen(f);
                }
                std::thread::sleep(Duration::from_millis(33));
            }
        });
    }
}

pub fn report(svc: &Arc<Lighting>) {
    for l in svc.link_statuses() {
        log::info!("simulation: {}: {:.1} fps of {:.1}, sent {}, failed {}, write {:.2} ms", l.device, l.fps, 1000.0 / l.render_ms, l.sent, l.failed, l.write_ms);
    }
}

