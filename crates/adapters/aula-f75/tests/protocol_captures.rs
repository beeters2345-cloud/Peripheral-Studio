//! Protocol and device logic checked against bytes captured from the official AULA app and the
//! owner's first backup (2026-12-11). These run without hardware.

use aula_f75::device::{F75, Timing};
use aula_f75::protocol::{self as p, LedBlock, Palette, PerKey};
use aula_f75::sim::SimKeyboard;
use ps_core::Rgb;

const LED: &[u8] = include_bytes!("fixtures/backup_led_block.bin");
const PALETTE: &[u8] = include_bytes!("fixtures/backup_palette.bin");
const PERKEY: &[u8] = include_bytes!("fixtures/backup_perkey_colors.bin");

fn captures() -> serde_json::Value {
    serde_json::from_str(include_str!("fixtures/official_app_writes.json")).unwrap()
}

fn cap(name: &str) -> (String, Vec<u8>) {
    let c = captures();
    let hdr = c[name]["hdr"].as_str().unwrap().to_string();
    let data = c[name]["data"].as_str().unwrap();
    let bytes = (0..data.len()).step_by(2).map(|i| u8::from_str_radix(&data[i..i + 2], 16).unwrap()).collect();
    (hdr, bytes)
}

fn hdr_hex(h: [u8; 8]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

const ORANGE: Rgb = Rgb::new(0xFF, 0x80, 0x00);

// ---- decoding the owner's backup -----------------------------------------------------------

#[test]
fn backup_lighting_block_decodes_to_the_confirmed_state() {
    // Owner confirmed: orange flowing effect = id 11, brightness 8, speed 3, colour slot 0.
    let b = LedBlock::from_bytes(LED).unwrap();
    assert_eq!(b.effect(), 11);
    assert_eq!(b.brightness(11), Some(8));
    assert_eq!(b.speed(11), Some(3));
    assert_eq!(b.colour(11), Some(0));
    assert_eq!(b.side_bar(), 2);
}

#[test]
fn backup_palette_has_orange_in_effect_11_slot_0() {
    assert_eq!(Palette::from_bytes(PALETTE).unwrap().get(11, 0), Some(ORANGE));
}

#[test]
fn backup_per_key_table_has_the_nine_orange_keys() {
    let pk = PerKey::from_bytes(PERKEY).unwrap();
    let lit: Vec<usize> = (0..p::SLOTS).filter(|&s| pk.get(s) != Rgb::BLACK).collect();
    // Esc, A, W, S, D, Left, Up, Down, Right
    assert_eq!(lit, [0, 9, 14, 15, 21, 77, 82, 83, 89]);
    assert!(lit.iter().all(|&s| pk.get(s) == ORANGE));
}

// ---- re-encoding what the app sent ---------------------------------------------------------

#[test]
fn self_define_save_matches_set_effect() {
    let (hdr, after) = cap("selfdefine_save_led");
    assert_eq!(hdr, hdr_hex(p::header(p::cmd::LED_WRITE, 0, p::LED_LEN as u16)));
    // Captured diff: [9]00>01 [10]0b>15. Undo it to get the block before Save.
    let mut before = after.clone();
    before[9] = 0x00;
    before[10] = 0x0B;
    let mut blk = LedBlock::from_bytes(&before).unwrap();
    blk.set_effect(p::EFFECT_SELF_DEFINE);
    assert_eq!(blk.0.to_vec(), after);
    assert_eq!(blk.effect(), p::EFFECT_SELF_DEFINE);
}

#[test]
fn per_key_write_payload_round_trips_and_is_planar() {
    let (hdr, data) = cap("selfdefine_f2_perkey");
    assert_eq!(hdr, hdr_hex(p::header(p::cmd::PERKEY_WRITE, 0, p::PERKEY_WRITE_LEN as u16)));
    assert_eq!(data.len(), p::PERKEY_WRITE_LEN);
    let pk = PerKey::from_bytes(&data).unwrap();
    assert_eq!(pk.write_payload().to_vec(), data);
    // "paint F2 green": F2 is matrix slot 18, so the green plane byte 126 + 18 = 144.
    assert_eq!(pk.get(18), Rgb::new(0, 0xFF, 0));
    assert_eq!(data[144], 0xFF);

    let mut built = PerKey::default();
    for s in 0..p::SLOTS {
        built.set(s, pk.get(s));
    }
    assert_eq!(built, pk);
}

#[test]
fn palette_writes_put_the_picker_colour_in_slot_0() {
    for (name, c) in [("palette_red", Rgb::new(255, 0, 0)), ("palette_green", Rgb::new(0, 255, 0)), ("palette_white", Rgb::WHITE)] {
        let (hdr, data) = cap(name);
        assert_eq!(hdr, hdr_hex(p::header(p::cmd::PALETTE_WRITE, 0, p::PALETTE_LEN as u16)));
        let pal = Palette::from_bytes(&data).unwrap();
        assert_eq!(pal.get(11, 0), Some(c), "{name}");
        let mut rebuilt = Palette::from_bytes(PALETTE).unwrap();
        for e in 0..24 {
            for s in 0..p::PALETTE_SLOTS {
                if let Some(x) = pal.get(e, s) {
                    rebuilt.set(e, s, x);
                }
            }
        }
        assert_eq!(&rebuilt.0[..504], &pal.0[..504], "{name}");
    }
}

#[test]
fn live_frame_is_interleaved_by_slot() {
    let (hdr, data) = cap("music_live_frame");
    assert_eq!(hdr, hdr_hex(p::header(p::cmd::LIVE_WRITE, 0, p::LIVE_LEN as u16)));
    let colors = p::decode_live(&data);
    assert_eq!(colors[73], ORANGE);
    assert_eq!(p::live_payload(&colors).to_vec(), data);
}

// ---- device logic against the simulated board ----------------------------------------------

fn sim() -> SimKeyboard {
    SimKeyboard::new(LED, PALETTE, PERKEY)
}

fn tmp() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("ps-f75-test-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn wrong_id_is_refused_before_any_write() {
    let mut s = sim();
    s.id = [0x01, 0, 0, 0, 0, 0x11];
    let r = F75::open_verified(s, Timing::instant());
    assert!(r.is_err());
}

#[test]
fn persistent_writes_need_a_backup_first() {
    let mut dev = F75::open_verified(sim(), Timing::instant()).unwrap();
    assert!(dev.update_led(|b| b.set_brightness(11, 5)).is_err());
    assert!(dev.write_per_key(&PerKey::default()).is_err());
    let s = dev.into_io();
    assert_eq!(s.writes(p::cmd::LED_WRITE) + s.writes(p::cmd::PERKEY_WRITE), 0);
}

#[test]
fn backup_matches_the_python_tool_format() {
    let root = tmp();
    let mut dev = F75::open_verified(sim(), Timing::instant()).unwrap();
    let dir = dev.backup(&root).unwrap();
    for f in ["led_block.bin", "keymap_layer0.bin", "keymap_layer3.bin", "palette.bin", "perkey_colors.bin", "manifest.json"] {
        assert!(dir.join(f).exists(), "{f} missing");
    }
    assert_eq!(std::fs::read(dir.join("led_block.bin")).unwrap(), LED);
    let m: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(m["files"]["led_block.bin"]["bytes"], 128);
    assert_eq!(m["device_id"], "0300000000cd");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_led_changes_only_lighting_bytes_and_verifies() {
    let root = tmp();
    let mut dev = F75::open_verified(sim(), Timing::instant()).unwrap();
    dev.backup(&root).unwrap();
    let after = dev
        .update_led(|b| {
            b.set_effect(2);
            b.set_brightness(2, 4);
            b.set_speed(2, 1);
            b.set_colour(2, p::COLOURFUL);
        })
        .unwrap();
    let before = LedBlock::from_bytes(LED).unwrap();
    assert_eq!(after.diff(&before), vec![10, 60, 61]);
    // Debounce (offset 3) is not a lighting setting: refused, nothing written.
    let writes = 1;
    assert!(dev.update_led(|b| b.0[3] = 4).is_err());
    let s = dev.into_io();
    assert_eq!(s.writes(p::cmd::LED_WRITE), writes);
    assert_eq!(s.led[10], 2);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn per_key_save_round_trips_through_the_board() {
    let root = tmp();
    let mut dev = F75::open_verified(sim(), Timing::instant()).unwrap();
    dev.backup(&root).unwrap();
    let mut pk = PerKey::default();
    pk.set(12, Rgb::new(10, 20, 30));
    dev.write_per_key(&pk).unwrap();
    assert_eq!(dev.read_per_key().unwrap(), pk);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn live_mode_switches_to_self_define_and_restores_the_effect() {
    let root = tmp();
    let mut dev = F75::open_verified(sim(), Timing::instant()).unwrap();
    dev.backup(&root).unwrap();
    let saved = dev.enter_live_mode().unwrap();
    assert_eq!(dev.read_led().unwrap().effect(), p::EFFECT_SELF_DEFINE);
    dev.leave_live_mode(&saved).unwrap();
    assert_eq!(dev.read_led().unwrap(), LedBlock::from_bytes(LED).unwrap());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn live_frames_respect_the_minimum_gap_and_repeat_unchanged_frames() {
    let mut dev = F75::open_verified(sim(), Timing::instant()).unwrap();
    let mut frame = vec![Rgb::BLACK; p::SLOTS];
    for i in 0..4 {
        frame[i] = Rgb::new(255, 0, 0);
        dev.stream(&frame).unwrap();
    }
    dev.stream(&frame).unwrap();
    let s = dev.into_io();
    assert_eq!(s.live.len(), 5, "a repeated frame is sent again, as the official app does");
    for w in s.live.windows(2) {
        let gap = w[1].0.duration_since(w[0].0);
        assert!(gap.as_millis() >= p::MIN_LIVE_GAP_MS as u128, "gap {gap:?}");
    }
}
