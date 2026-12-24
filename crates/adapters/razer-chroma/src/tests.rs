use super::*;
use crate::protocol as p;
use crate::sim::SimDevice;
use ps_devices::get;

fn params(id: &str) -> RazerParams {
    get(id).unwrap_or_else(|| panic!("{id}")).razer().unwrap().clone()
}

fn col(interface: i32, page: u16, usage: u16, pid: u16, tag: &str) -> Collection {
    Collection {
        path: format!("p-{tag}"), vid: VID, pid, release: 0x100, interface, usage_page: page, usage,
        product: String::new(), manufacturer: String::new(), serial: String::new(), physical_id: "usb1".into(),
    }
}

#[test]
fn claims_database_models_but_not_the_naga_pro() {
    assert!(RazerChroma.claims(VID, 0x00AF), "Cobra Pro wired");
    assert!(RazerChroma.claims(VID, 0x00B0), "Cobra Pro receiver");
    assert!(RazerChroma.claims(VID, 0x0C04), "Firefly V2");
    assert!(!RazerChroma.claims(VID, 0x008F), "the Naga Pro keeps its own adapter");
    assert!(!RazerChroma.claims(VID, 0xFFFF));
    assert!(!RazerChroma.claims(0x046D, 0x00AF), "other vendors");
}

#[test]
fn nothing_is_sent_without_permission() {
    let cols = [col(0, 1, 2, 0x00AF, "ctl")];
    let d = RazerChroma.describe("usb1", &cols, &ProbeContext::default());
    assert!(matches!(d.identity, Identity::IdsOnly(_)), "{:?}", d.identity);
    assert_eq!(d.adapter.as_deref(), Some("razer-cobra-pro"), "permissions and profiles are per model");
    assert_eq!(d.kind, ps_core::DeviceKind::Mouse);
    assert_eq!(d.lighting, Some(LightingModel::ZoneRgb));
    let l = d.layout.unwrap();
    assert_eq!(l.led_slots, 11);
    assert_eq!(l.keys.len(), 11, "logo, wheel and 9 underglow LEDs, each selectable");
}

#[test]
fn detection_only_models_are_never_opened() {
    let def = ps_devices::all().into_iter().find(|d| d.razer().is_none() && d.vendor == "Razer" && d.status == ps_devices::Status::DetectionOnly);
    if let Some(def) = def {
        let (v, p) = def.usb[0].ids().unwrap();
        assert!(!RazerChroma.claims(v, p), "{} has no Razer protocol entry", def.id);
    }
    let ctx = ProbeContext { permitted: vec!["razer-cobra-pro".into()], ..Default::default() };
    // Permitted, but the control interface is missing: the open fails without sending.
    let d = RazerChroma.describe("usb1", &[col(1, 0x0C, 1, 0x00AF, "consumer")], &ctx);
    assert!(matches!(d.identity, Identity::Deferred(_)), "{:?}", d.identity);
}

#[test]
fn control_collection_follows_the_definition() {
    let p = params("razer-basilisk-v3");
    assert_eq!(p.control, [3, 0x0C, 1], "Basilisk V3 uses interface 3, consumer page");
    let cols = [col(0, 1, 2, 0x0099, "mouse"), col(3, 0x0C, 1, 0x0099, "ctl")];
    assert_eq!(control_collection(&p, &cols).unwrap().path, "p-ctl");
}

#[test]
fn cobra_pro_frame_addresses_each_led() {
    let p = params("razer-cobra-pro");
    let sim = SimDevice::new(0x1F, 11);
    let mut r = Razer::new(sim.clone(), p, Timing::instant());
    assert_eq!(r.firmware().unwrap(), "v1.03");
    let mut frame = vec![[0u8; 3]; 11];
    frame[0] = [255, 0, 0]; // logo
    frame[1] = [0, 255, 0]; // wheel
    frame[10] = [0, 0, 255]; // last underglow LED
    assert_eq!(r.frame(&frame).unwrap(), FrameResult::Sent);
    let s = sim.state();
    assert_eq!(s.frame, frame);
    assert!(s.custom_mode);
    // One row command and one volatile mode switch.
    let cmds: Vec<(u8, u8)> = s.received.iter().skip(1).map(|r| (r[6], r[7])).collect();
    assert_eq!(cmds, vec![(0x0F, 0x03), (0x0F, 0x02)]);
    assert_eq!(s.received[2][8], protocol::NOSTORE, "mode switch is volatile");
}

#[test]
fn unchanged_frames_are_not_resent() {
    let sim = SimDevice::new(0x3F, 19);
    let mut r = Razer::new(sim.clone(), params("razer-firefly-v2"), Timing::instant());
    let f = vec![[10u8, 20, 30]; 19];
    assert_eq!(r.frame(&f).unwrap(), FrameResult::Sent);
    let n = sim.state().received.len();
    assert_eq!(r.frame(&f).unwrap(), FrameResult::Unchanged);
    assert_eq!(sim.state().received.len(), n, "no USB traffic for a duplicate frame");
    let mut g = f.clone();
    g[0] = [0, 0, 0];
    assert_eq!(r.frame(&g).unwrap(), FrameResult::Sent);
    assert_eq!(sim.state().frame[0], [0, 0, 0], "black really turns the LED off");
}

#[test]
fn frames_are_rate_limited() {
    let sim = SimDevice::new(0x3F, 19);
    let mut t = Timing::instant();
    t.frame_interval = std::time::Duration::from_secs(60);
    let mut r = Razer::new(sim, params("razer-firefly-v2"), t);
    assert_eq!(r.frame(&[[1, 1, 1]; 19]).unwrap(), FrameResult::Sent);
    assert_eq!(r.frame(&[[2, 2, 2]; 19]).unwrap(), FrameResult::TooSoon);
}

#[test]
fn wrong_transaction_id_falls_back_to_the_alternative_on_reads_only() {
    let p = params("razer-firefly-v2-pro");
    let alt = p.alt_transaction_id.clone().expect("the sources disagree on this model");
    let alt = ps_devices::parse_hex(&alt).unwrap();
    let sim = SimDevice::new(alt, 17);
    let mut r = Razer::new(sim.clone(), p, Timing::instant());
    assert!(r.firmware().is_ok());
    assert_eq!(r.transaction_id(), alt, "the id that answered is kept");
    // Only firmware reads were sent while searching.
    assert!(sim.state().received.iter().all(|x| (x[6], x[7]) == (0x00, 0x81)));
}

#[test]
fn busy_replies_are_retried() {
    let sim = SimDevice::new(0x1F, 11);
    sim.state().busy_replies = 2;
    let mut r = Razer::new(sim, params("razer-cobra-pro"), Timing::instant());
    assert!(r.firmware().is_ok());
    assert_eq!(r.busy, 2);
}

#[test]
fn disconnection_is_an_error_not_a_hang() {
    let sim = SimDevice::new(0x1F, 11);
    sim.state().unplugged = true;
    let mut r = Razer::new(sim, params("razer-cobra-pro"), Timing::instant());
    assert!(r.frame(&[[1, 1, 1]; 11]).is_err());
}

#[test]
fn dpi_and_polling_are_validated() {
    let sim = SimDevice::new(0x1F, 11);
    let mut r = Razer::new(sim.clone(), params("razer-cobra-pro"), Timing::instant());
    r.set_dpi(1600, 1600).unwrap();
    assert_eq!(r.dpi().unwrap(), (1600, 1600));
    assert!(r.set_dpi(30001, 800).is_err(), "above the sensor's maximum");
    assert!(r.set_dpi(50, 50).is_err());
    r.set_polling(500).unwrap();
    assert_eq!(r.polling().unwrap(), 500);
    assert!(r.set_polling(8000).is_err(), "not offered on this mouse");
}

#[test]
fn hyperpolling_mice_use_the_hyperpolling_commands() {
    let p = params("razer-viper-v3-pro");
    assert!(p.hyperpolling);
    let sim = SimDevice::new(0x1F, 0);
    let mut r = Razer::new(sim.clone(), p, Timing::instant());
    r.set_polling(4000).unwrap();
    let sent: Vec<(u8, u8, u8)> = sim.state().received.iter().map(|x| (x[6], x[7], x[8])).collect();
    assert_eq!(sent, vec![(0x00, 0x40, 0), (0x00, 0x40, 1)]);
    assert_eq!(r.polling().unwrap(), 4000);
}

#[test]
fn mice_without_rgb_refuse_frames() {
    let sim = SimDevice::new(0x1F, 0);
    let mut r = Razer::new(sim.clone(), params("razer-viper-v3-pro"), Timing::instant());
    assert!(r.frame(&[[255, 255, 255]]).is_err());
    assert!(sim.state().received.is_empty());
}

#[test]
fn battery_is_scaled_to_a_percentage() {
    let sim = SimDevice::new(0x1F, 11);
    sim.state().battery_raw = 255;
    sim.state().charging = true;
    let mut r = Razer::new(sim, params("razer-cobra-pro"), Timing::instant());
    assert_eq!(r.battery().unwrap(), (100, true));
}

#[test]
fn every_razer_definition_encodes_valid_frames() {
    for d in ps_devices::all() {
        let Some(p) = d.razer() else { continue };
        if p.frame == RazerFrame::None {
            continue;
        }
        let tid = ps_devices::parse_hex(&p.transaction_id).unwrap();
        let leds = usize::from(p.rows) * usize::from(p.cols);
        let sim = SimDevice::new(tid, leds);
        sim.state().cols = usize::from(p.cols);
        let mut r = Razer::new(sim.clone(), p.clone(), Timing::instant());
        let frame: Vec<[u8; 3]> = (0..leds).map(|i| [i as u8, 255 - i as u8, 7]).collect();
        r.frame(&frame).unwrap_or_else(|e| panic!("{}: {e}", d.id));
        if p.frame == RazerFrame::PerLed {
            let s = sim.state();
            for (i, id) in p.led_ids.iter().enumerate() {
                let id = ps_devices::parse_hex(id).unwrap();
                assert_eq!(s.led_rgb.get(&id), Some(&frame[i]), "{}: LED {id:#04x} gets its colour", d.id);
            }
        } else {
            assert_eq!(sim.state().frame, frame, "{}: every LED lands in its slot", d.id);
        }
        for z in &d.zones {
            assert!(usize::from(z.led) < leds, "{}", d.id);
        }
    }
}

#[test]
fn per_led_mice_set_each_led_by_its_id_and_never_store() {
    // DeathAdder Chroma: OpenRGB order logo (0x04), scroll wheel (0x01).
    let p = params("razer-deathadder-chroma");
    assert_eq!(p.frame, RazerFrame::PerLed);
    assert_eq!(p.led_ids, vec!["0x04".to_string(), "0x01".to_string()]);
    let sim = SimDevice::new(0x1F, 2);
    let mut r = Razer::new(sim.clone(), p, Timing::instant());
    assert_eq!(r.frame(&[[255, 0, 0], [0, 0, 255]]).unwrap(), FrameResult::Sent);
    {
        let s = sim.state();
        assert_eq!(s.led_rgb.get(&0x04), Some(&[255, 0, 0]), "logo");
        assert_eq!(s.led_rgb.get(&0x01), Some(&[0, 0, 255]), "scroll wheel");
        assert!(s.led_on.contains(&0x04) && s.led_on.contains(&0x01), "both switched on first");
        assert!(s.led_static.contains(&0x04) && s.led_static.contains(&0x01));
        // Every lighting command is volatile (storage byte 0).
        for rep in s.received.iter().filter(|r| r[6] == 0x03) {
            assert_eq!(rep[8], p::NOSTORE, "{:02X}/{:02X} must not store", rep[6], rep[7]);
        }
    }
    // Only the LED that changed is sent again.
    let before = sim.state().received.len();
    assert_eq!(r.frame(&[[255, 0, 0], [0, 255, 0]]).unwrap(), FrameResult::Sent);
    let s = sim.state();
    let new: Vec<_> = s.received[before..].iter().collect();
    assert_eq!(new.len(), 1, "one LED changed");
    assert_eq!((new[0][6], new[0][7], new[0][9]), (0x03, 0x01, 0x01));
    assert_eq!(s.led_rgb.get(&0x01), Some(&[0, 255, 0]));
}

#[test]
fn per_led_allow_list_refuses_stored_or_other_effects() {
    assert!(p::led_rgb(4, [1, 2, 3]).allowed());
    assert!(p::led_on(4).allowed());
    assert!(p::led_static(4).allowed());
    let stored = p::Command { args: vec![p::VARSTORE, 4, 1, 2, 3], ..p::led_rgb(4, [1, 2, 3]) };
    assert!(!stored.allowed(), "colour stored in the device");
    let off = p::Command { args: vec![p::NOSTORE, 4, 0], ..p::led_on(4) };
    assert!(!off.allowed(), "only switching on is needed");
    let blink = p::Command { args: vec![p::NOSTORE, 4, 1], ..p::led_static(4) };
    assert!(!blink.allowed(), "only the static effect");
}

#[test]
fn models_with_a_two_led_frame_get_both_zones() {
    for (id, n) in [("razer-deathadder-v2", 2), ("razer-naga-x", 2), ("razer-deathadder-v2-lite", 1), ("razer-naga-epic-chroma", 2), ("razer-mamba-2012", 1)] {
        let d = ps_devices::get(id).unwrap();
        assert_eq!(d.zones.len(), n, "{id}");
        assert_eq!(lighting_model(d), Some(LightingModel::ZoneRgb), "{id} gets lighting");
    }
}

#[test]
fn mice_without_lighting_offer_no_lighting() {
    for id in ["razer-viper-v2-pro", "razer-deathadder-v3", "razer-viper-v4-pro", "razer-pro-click"] {
        let d = ps_devices::get(id).unwrap();
        assert_eq!(d.feature("lighting"), Some(ps_devices::FeatureStatus::Unsupported), "{id}");
        assert_eq!(lighting_model(d), None, "{id} shows no lighting controls");
    }
}

#[test]
fn docks_are_accessories_with_lighting() {
    for (id, n) in [("razer-mouse-dock", 1), ("razer-mouse-dock-v2-pro", 8), ("razer-mouse-bungee-v3-chroma", 8)] {
        let d = ps_devices::get(id).unwrap();
        assert_eq!(d.kind, ps_devices::Kind::Accessory, "{id}");
        assert_eq!(d.zones.len(), n, "{id}");
        assert_eq!(lighting_model(d), Some(LightingModel::ZoneRgb), "{id}");
    }
}

#[test]
fn razer_keyboards_light_each_key_at_its_matrix_position() {
    // BlackWidow V3 (OpenRGB): extended frame 6x22, tid 0x3F, control on interface 3, consumer page.
    let d = ps_devices::get("razer-blackwidow-v3").unwrap();
    let p = d.razer().unwrap();
    assert_eq!((p.frame, p.rows, p.cols, p.transaction_id.as_str()), (RazerFrame::Extended, 6, 22, "0x3F"));
    assert_eq!(p.control, [3, 0x0C, 1]);
    assert_eq!(lighting_model(d), Some(LightingModel::ZoneRgb));
    let l = ps_devices::layout(d).unwrap();
    let led = |label: &str| l.keys.iter().find(|k| k.label == label).and_then(|k| k.led).unwrap_or_else(|| panic!("{label}"));
    assert_eq!(led("Esc"), 1, "row 0, column 1");
    assert_eq!(led("Q"), 2 * 22 + 2, "row 2, column 2");
    assert_eq!(led("Enter"), 3 * 22 + 14);
    // A frame lighting only Q reaches only Q's slot.
    let sim = SimDevice::new(0x3F, 6 * 22);
    sim.state().cols = 22;
    let mut r = Razer::new(sim.clone(), p.clone(), Timing::instant());
    let mut frame = vec![[0u8; 3]; 6 * 22];
    frame[usize::from(led("Q"))] = [9, 8, 7];
    r.frame(&frame).unwrap();
    let s = sim.state();
    assert_eq!(s.received.iter().filter(|r| (r[6], r[7]) == (0x0F, 0x03)).count(), 6, "one report per row");
    assert!(s.custom_mode);
    assert_eq!(s.frame[2 * 22 + 2], [9, 8, 7], "Q");
    assert_eq!(s.frame.iter().filter(|c| **c != [0, 0, 0]).count(), 1, "nothing else lit");
}

#[test]
fn firmware_dependent_control_interfaces_are_tried_in_order() {
    let p = params("razer-blackwidow-v4");
    assert_eq!(p.control, [3, 0x01, 0x00]);
    assert_eq!(p.alt_control, vec![[3, 0x0C, 0x01]]);
    let cols = [col(0, 1, 6, 0x0287, "kbd"), col(3, 0x0C, 1, 0x0287, "ctl")];
    assert_eq!(control_collection(&p, &cols).unwrap().path, "p-ctl", "newer firmware");
}

#[test]
fn every_razer_keyboard_key_led_fits_its_frame() {
    let mut n = 0;
    for d in ps_devices::all().into_iter().filter(|d| d.kind == ps_devices::Kind::Keyboard && d.vendor == "Razer") {
        let p = d.razer().unwrap();
        let l = ps_devices::layout(d).unwrap_or_else(|| panic!("{} has a drawing", d.id));
        let slots = usize::from(p.rows) * usize::from(p.cols);
        let mut seen = std::collections::BTreeSet::new();
        for k in &l.keys {
            if let Some(led) = k.led {
                assert!(usize::from(led) < slots, "{} {}", d.id, k.id);
                assert!(seen.insert(led), "{}: two keys share LED {led}", d.id);
            }
        }
        n += 1;
    }
    assert!(n >= 50, "{n} Razer keyboards");
}
