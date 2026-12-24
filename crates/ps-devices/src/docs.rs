//! Generated documentation and data exports (compatibility table, UI demo gallery).

use std::fmt::Write;

use crate::{Definition, FeatureStatus, Kind, Protocol, Status, all, counts, layout};

fn feat(d: &Definition, id: &str) -> &'static str {
    match d.feature(id) {
        Some(FeatureStatus::Verified) => "Verified",
        Some(FeatureStatus::Unverified) => "Unverified",
        Some(FeatureStatus::NotImplemented) => "Not yet",
        Some(FeatureStatus::Unsupported) => "No (hardware)",
        None => "–",
    }
}

fn connections(d: &Definition) -> String {
    let mut c: Vec<&str> = d
        .usb
        .iter()
        .map(|u| match u.connection {
            ps_core::Connection::Wired => "Wired",
            ps_core::Connection::Receiver => "Receiver",
            ps_core::Connection::Bluetooth => "Bluetooth",
        })
        .collect();
    c.dedup();
    c.join(", ")
}

fn ids(d: &Definition) -> String {
    d.usb.iter().map(|u| format!("`{}:{}`", u.vid.to_uppercase(), u.pid.to_uppercase())).collect::<Vec<_>>().join(" ")
}

fn zones(d: &Definition) -> String {
    match d.kind {
        Kind::Keyboard => match layout(d) {
            Some(l) => format!("{} keys", l.keys.len()),
            None => "–".into(),
        },
        _ if d.zones.is_empty() => "None".into(),
        _ => format!("{} ({})", d.zones.len(), d.zones.iter().map(|z| z.label.as_str()).collect::<Vec<_>>().join(", ")),
    }
}

fn drawing(d: &Definition) -> &'static str {
    let acc = d.art.as_ref().map(|a| a.accuracy.as_str()).unwrap_or(if matches!(d.protocol, Protocol::Adapter { .. }) { "reference" } else { "" });
    match acc {
        "reference" => "Checked against references",
        "approximate" => "Approximate",
        _ => "–",
    }
}

/// `docs/hardware-compatibility.md`, generated from the database.
pub fn compatibility_markdown() -> String {
    let mut s = String::new();
    s.push_str("# Hardware compatibility\n\n");
    s.push_str("<!-- Generated from crates/ps-devices/devices/*.json by `cargo test -p ps-devices` with UPDATE_DOCS=1. Do not edit by hand. -->\n\n");
    s.push_str("**Verified** means implemented and tested on a physical device. **Implemented, unverified** means built from documented protocols (vendor captures, or facts from open-source projects, used without copying their code) and covered by automated tests, but not yet tested on the device. **Detection only** means Peripheral Studio recognises and draws the device but sends it nothing. **Unsupported** means there is not enough reliable information to control it safely.\n\n");
    s.push_str("Nothing is sent to an unverified device until you turn on **Sync** for it (Settings → Hardware tests). Live lighting is always volatile: nothing is written to the device's memory.\n\n");
    s.push_str("## Summary\n\n| Status | Products |\n|---|---|\n");
    for (st, n) in counts() {
        let _ = writeln!(s, "| {} | {n} |", st.label());
    }
    let _ = writeln!(s, "| **Total researched** | **{}** |\n", all().len());
    let unlit = all().into_iter().filter(|d| d.feature("lighting") == Some(FeatureStatus::Unsupported)).count();
    let _ = writeln!(s, "Of these, {unlit} have **no controllable lighting** in hardware (their Lighting column reads \"No (hardware)\"); Peripheral Studio shows them no lighting controls.\n");

    for (kind, title) in [(Kind::Keyboard, "Keyboards"), (Kind::Mouse, "Mice"), (Kind::Mousepad, "Mousepads"), (Kind::Accessory, "Accessories")] {
        let list: Vec<&Definition> = all().into_iter().filter(|d| d.kind == kind).collect();
        if list.is_empty() {
            continue;
        }
        let _ = writeln!(s, "## {title}\n");
        s.push_str("| Device | Status | Connections | USB ids | Lighting | Zones / keys | DPI | Polling | Battery | Remap | Drawing |\n|---|---|---|---|---|---|---|---|---|---|---|\n");
        let mut list = list;
        list.sort_by(|a, b| a.status.cmp(&b.status).then(a.model.cmp(&b.model)));
        for d in &list {
            let _ = writeln!(
                s,
                "| {} {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                d.vendor,
                d.model,
                d.status.label(),
                connections(d),
                ids(d),
                feat(d, "lighting"),
                zones(d),
                feat(d, "dpi"),
                feat(d, "polling"),
                feat(d, "battery"),
                feat(d, "remap"),
                drawing(d)
            );
        }
        s.push('\n');
        let notes: Vec<&&Definition> = list.iter().filter(|d| !d.limitations.is_empty()).collect();
        if !notes.is_empty() {
            let _ = writeln!(s, "### {title}: limitations\n");
            for d in notes {
                let _ = writeln!(s, "- **{} {}**: {}", d.vendor, d.model, d.limitations.join(" "));
            }
            s.push('\n');
        }
    }
    s.push_str("## Operating systems\n\nWindows 10 and 11 are the primary platforms. On Linux (beta) the same devices are reached through hidraw with the udev rules in `packaging/linux`; nothing on Linux has been verified on hardware yet.\n\n");
    s.push_str("## Adding a device\n\nA device is one JSON file in `crates/ps-devices/devices/` (format: `docs/device-definitions.md`). A definition can only use a protocol family Peripheral Studio already implements; anything else stays detection only.\n\n");
    // Hand-maintained platform and feature detail for the devices tested on hardware.
    // Normalised: a Windows checkout has CRLF line endings, the generated file has LF.
    s.push_str(&include_str!("../tested-devices.md").replace("\r\n", "\n"));
    s
}

/// The database as JSON for the UI demo gallery (`app/src/dev/devices.generated.json`): each
/// definition with its built layout, so every drawing can be checked without hardware.
pub fn gallery_json() -> String {
    let items: Vec<serde_json::Value> = all()
        .into_iter()
        .map(|d| {
            serde_json::json!({
                "id": d.id,
                "vendor": d.vendor,
                "model": d.model,
                "kind": d.kind,
                "status": d.status,
                "experimental": d.experimental || d.direct().is_some(),
                "connections": d.usb.iter().map(|u| u.connection).collect::<Vec<_>>(),
                "vid": d.usb.first().map(|u| u.vid.clone()),
                "pid": d.usb.first().map(|u| u.pid.clone()),
                "variants": d.keyboards.iter().map(|k| k.variant.clone()).collect::<Vec<_>>(),
                "layout": layout(d),
                "features": d.features,
                "limitations": d.limitations,
            })
        })
        .collect();
    serde_json::to_string_pretty(&items).expect("json") + "\n"
}

fn licence_of(source: &str) -> &'static str {
    let s = source.to_ascii_lowercase();
    if s.contains("openrazer") || s.contains("openrgb") || s.contains("aulatoolkit") || s.contains("aula-f87-control") {
        "GPL-2.0 (facts only, no code)"
    } else if s.contains("(mit)") || s.contains("vitalyart") || s.contains("f75ctl") || s.contains("aula-studio") {
        "MIT (facts only)"
    } else if s.starts_with("research/") || s.contains("captured") {
        "Peripheral Studio research"
    } else if s.starts_with("http") {
        "Public page (facts only)"
    } else {
        "Reference (facts only)"
    }
}

fn protocol_family(d: &Definition) -> String {
    match &d.protocol {
        Protocol::Adapter { adapter } => format!("Dedicated adapter `{adapter}`"),
        Protocol::Razer(r) => format!(
            "Razer 90-byte report, transaction id {}{}, {} frame {}×{}",
            r.transaction_id,
            r.alt_transaction_id.as_ref().map(|a| format!(" (or {a})")).unwrap_or_default(),
            match r.frame {
                crate::RazerFrame::Extended => "extended",
                crate::RazerFrame::Standard => "standard",
                crate::RazerFrame::StandardOneRow => "one-row",
                crate::RazerFrame::PerLed => "per-LED",
                crate::RazerFrame::None => "no",
            },
            r.rows,
            r.cols
        ),
        Protocol::AulaLive => "AULA report 6, live per-key frame `0x08` only (126 slots)".into(),
        Protocol::AulaSonix => "AULA SONiX 64-byte feature reports (usage page FF13), live frame `0x20`".into(),
        Protocol::Bloody(b) => format!("A4Tech Bloody report 7 direct colour on {}:{}, {} LEDs", b.usage_page, b.usage, b.leds),
        Protocol::Direct(p) => format!(
            "Experimental direct colour, driver `{}` on interface {} ({:04X}:{:04X})",
            serde_json::to_string(&p.driver).unwrap_or_default().trim_matches('"'),
            p.control[0],
            p.control[1],
            p.control[2]
        ),
        Protocol::None => "None implemented".into(),
    }
}

/// `docs/hardware-research.md`: per product, where every fact comes from and under which licence,
/// generated from the database so it cannot drift from what the app does.
pub fn research_markdown() -> String {
    let mut s = String::new();
    s.push_str("# Hardware research\n\n");
    s.push_str("<!-- Generated from crates/ps-devices/devices/*.json by `cargo test -p ps-devices` with UPDATE_DOCS=1. Do not edit by hand. -->\n\n");
    s.push_str("Every product in Peripheral Studio's device database, with the facts it is built from. Sources under the GPL (OpenRazer, OpenRGB) and other projects were read for protocol facts only: command numbers, USB ids, LED counts and order. No code was copied, so Peripheral Studio stays Apache-2.0. The detailed notes are in `research/devices/` (Razer protocol: `razer-protocol.md`, per-device facts: `razer-openrazer-facts.json`, geometry: `razer-geometry.json`, AULA: `aula-keyboards.json` and `aula-layouts.md`).\n\n");
    s.push_str("Generated definitions are rebuilt from those files by `tools/devices/gen_razer.py` and `tools/devices/gen_aula.py`.\n\n");
    for d in all() {
        let _ = writeln!(s, "## {} {}\n", d.vendor, d.model);
        let _ = writeln!(s, "| | |\n|---|---|");
        let _ = writeln!(s, "| Database id | `{}` |", d.id);
        let _ = writeln!(s, "| Kind | {:?} |", d.kind);
        let _ = writeln!(s, "| USB ids | {} |", d.usb.iter().map(|u| format!("`{}:{}` {:?}{}{}", u.vid.to_uppercase(), u.pid.to_uppercase(), u.connection, if u.generic { " (shared)" } else { "" }, u.product.as_ref().map(|p| format!(", product \"{p}\"")).unwrap_or_default())).collect::<Vec<_>>().join("; "));
        if !d.model_ids.is_empty() {
            let _ = writeln!(s, "| AULA model ids | {} |", d.model_ids.join(", "));
        }
        let _ = writeln!(s, "| Protocol | {} |", protocol_family(d));
        let caps: Vec<String> = d.features.iter().map(|(k, f)| format!("{k}: {}", match f.status {
            FeatureStatus::Verified => "verified",
            FeatureStatus::Unverified => "implemented, unverified",
            FeatureStatus::NotImplemented => "not implemented",
            FeatureStatus::Unsupported => "hardware cannot",
        })).collect();
        let _ = writeln!(s, "| Capabilities | {} |", if caps.is_empty() { "–".into() } else { caps.join("; ") });
        let _ = writeln!(s, "| Drawing | {} |", drawing(d));
        let _ = writeln!(s, "| Verification | {} |", d.status.label());
        s.push('\n');
        if !d.limitations.is_empty() {
            s.push_str("Known limitations:\n\n");
            for l in &d.limitations {
                let _ = writeln!(s, "- {l}");
            }
            s.push('\n');
        }
        s.push_str("Sources:\n\n");
        for src in &d.sources {
            let _ = writeln!(s, "- {src} ({})", licence_of(src));
        }
        s.push('\n');
    }
    s
}

/// `packaging/linux/70-peripheral-studio.rules`: hidraw access for the logged-in user to exactly
/// the USB ids of models Peripheral Studio can control (no detection-only ids, no other devices).
pub fn udev_rules() -> String {
    let mut s = String::from("# Peripheral Studio: access to the supported devices' HID interfaces for the user at the seat.\n\
# Generated from crates/ps-devices/devices/*.json by `cargo test -p ps-devices` with UPDATE_DOCS=1.\n\
# `uaccess` grants the logged-in local user access to these devices only (no root, no other\n\
# USB devices). Installed by the DEB/RPM packages; AppImage users copy it by hand:\n\
#   sudo cp 70-peripheral-studio.rules /etc/udev/rules.d/ && sudo udevadm control --reload && sudo udevadm trigger\n\
#\n\
# The ASUS TUF A14 keyboard backlight needs no rule: it is set through systemd-logind's\n\
# SetBrightness, which the active session user may already use.\n");
    let mut seen = std::collections::BTreeSet::new();
    for d in all() {
        if !d.controllable() || d.kind == Kind::Keyboard && d.vendor == "ASUS" {
            continue;
        }
        let ids: Vec<_> = d.usb.iter().filter(|u| u.connection != ps_core::Connection::Bluetooth).filter(|u| seen.insert((u.vid.to_lowercase(), u.pid.to_lowercase()))).collect();
        if ids.is_empty() {
            continue;
        }
        let _ = writeln!(s, "\n# {} {} ({})", d.vendor, d.model, d.status.label());
        for u in ids {
            let _ = writeln!(s, "SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"{}\", ATTRS{{idProduct}}==\"{}\", TAG+=\"uaccess\"", u.vid.to_lowercase(), u.pid.to_lowercase());
        }
    }
    s
}

pub fn status_rank(s: Status) -> u8 {
    s as u8
}
