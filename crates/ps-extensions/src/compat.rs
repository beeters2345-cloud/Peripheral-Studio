//! Compatibility reports: what an owner saw when Peripheral Studio lit their device.
//!
//! The app writes one after the guided test ("Test this device"); the owner reads it and decides
//! whether to share it. A report holds the model, never the unit: no serial number, instance id,
//! user name or path. It is a claim by its sender. It changes no device's status by itself and
//! can never allow a new command.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "peripheral-studio-compat/1";
pub const MAX_NOTES: usize = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Report {
    pub format: String,
    pub app_version: String,
    /// `windows` or `linux`.
    pub platform: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub device: Device,
    pub answers: Vec<Answer>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Derived from the answers; checked when a report is read.
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Device {
    pub name: String,
    /// Definition id, when the model has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    pub driver: String,
    /// `VVVV:PPPP`.
    pub usb: String,
    /// `wired`, `receiver` or `bluetooth`.
    pub connection: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware: Option<String>,
    /// `if1 FF00:0001` for every HID collection.
    #[serde(default)]
    pub interfaces: Vec<String>,
    /// Regional arrangement the drawing used (`ISO`, `JIS`…), when the model has several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrangement: Option<String>,
    /// How many lights the drawing has.
    pub lights: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum Answer {
    /// Every light was switched off.
    Dark { ok: bool },
    /// One light was lit alone.
    Light { led: u16, key: String, seen: Seen },
    /// One light was lit in `sent` (red, green, blue or white).
    Colour { sent: Colour, seen: ColourSeen },
    /// Sync was turned off: the device shows its own lighting again.
    Returned { seen: Returned },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seen {
    This,
    Another,
    Nothing,
    Several,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Colour {
    Red,
    Green,
    Blue,
    White,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourSeen {
    Red,
    Green,
    Blue,
    White,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Returned {
    Yes,
    AfterReplug,
    No,
}

/// What the answers support. None of these is "Verified": that needs the project's own test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Something was wrong: the answers say what.
    Problem,
    /// Stopped before the first light, the colours and the return were all answered.
    Incomplete,
    /// The right light, the right colours, and the device's own lighting came back.
    FirstLight,
    /// The same, and every light in the drawing was confirmed one by one.
    FullMap,
}

pub fn outcome(d: &Device, answers: &[Answer]) -> Outcome {
    let mut lights = BTreeSet::new();
    let mut colours = BTreeSet::new();
    let (mut dark, mut returned) = (false, false);
    for a in answers {
        match a {
            Answer::Dark { ok: true } => dark = true,
            Answer::Light { led, seen: Seen::This, .. } => {
                lights.insert(*led);
            }
            Answer::Colour { sent, seen } if same(*sent, *seen) => {
                colours.insert(*sent);
            }
            Answer::Returned { seen: Returned::Yes | Returned::AfterReplug } => returned = true,
            _ => return Outcome::Problem,
        }
    }
    match dark && returned && colours.len() == 4 && !lights.is_empty() {
        false => Outcome::Incomplete,
        true if lights.len() >= usize::from(d.lights) => Outcome::FullMap,
        true => Outcome::FirstLight,
    }
}

fn same(a: Colour, b: ColourSeen) -> bool {
    matches!((a, b), (Colour::Red, ColourSeen::Red) | (Colour::Green, ColourSeen::Green) | (Colour::Blue, ColourSeen::Blue) | (Colour::White, ColourSeen::White))
}

impl Report {
    pub fn new(app_version: &str, platform: &str, date: String, device: Device, answers: Vec<Answer>, notes: String) -> Result<Self, Vec<String>> {
        let outcome = outcome(&device, &answers);
        let r = Self { format: FORMAT.into(), app_version: app_version.into(), platform: platform.into(), date, device, answers, notes: notes.trim().into(), outcome };
        let p = r.problems();
        if p.is_empty() { Ok(r) } else { Err(p) }
    }

    /// Reads and checks a report file.
    pub fn parse(text: &str) -> Result<Self, Vec<String>> {
        if text.len() > 256 * 1024 {
            return Err(vec!["The report is too large.".into()]);
        }
        let r: Self = serde_json::from_str(text).map_err(|e| vec![format!("Not a compatibility report: {e}")])?;
        let p = r.problems();
        if p.is_empty() { Ok(r) } else { Err(p) }
    }

    /// Everything wrong with the report, including anything that could identify its sender.
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        let mut no = |m: &str| p.push(m.to_string());
        if self.format != FORMAT {
            no("The format is not known to this version.");
        }
        if !matches!(self.platform.as_str(), "windows" | "linux" | "macos") {
            no("The platform is not known.");
        }
        let d = self.date.as_bytes();
        if d.len() != 10 || d.iter().enumerate().any(|(i, b)| if i == 4 || i == 7 { *b != b'-' } else { !b.is_ascii_digit() }) {
            no("The date is not YYYY-MM-DD.");
        }
        let usb: Vec<&str> = self.device.usb.split(':').collect();
        if usb.len() != 2 || usb.iter().any(|x| x.len() != 4 || !x.chars().all(|c| c.is_ascii_hexdigit())) {
            no("The USB ids are not VVVV:PPPP.");
        }
        if !matches!(self.device.connection.as_str(), "wired" | "receiver" | "bluetooth") {
            no("The connection is not known.");
        }
        if self.answers.is_empty() || self.answers.len() > 2000 {
            no("The report has no answers, or too many.");
        }
        if self.notes.chars().count() > MAX_NOTES {
            no("The notes are too long.");
        }
        let text = serde_json::to_string(self).unwrap_or_default().to_ascii_lowercase();
        // Paths, instance ids and addresses. Backslashes are doubled in JSON.
        if ["\\\\users\\\\", "/home/", "/users/", "\\\\?\\\\", "vid_", "hid#"].iter().any(|x| text.contains(x)) || self.notes.contains('@') {
            no("The report contains a path, a device instance or an address. Remove it from the notes.");
        }
        if self.outcome != outcome(&self.device, &self.answers) {
            no("The outcome does not follow from the answers.");
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> Device {
        Device {
            name: "Logitech G815".into(), definition: Some("logitech-g815".into()), driver: "logitech-g815".into(), usb: "046D:C33F".into(), connection: "wired".into(),
            firmware: None, interfaces: vec!["if1 FF43:0602".into()], arrangement: Some("ISO".into()), lights: 2,
        }
    }

    fn good() -> Vec<Answer> {
        use ColourSeen as S;
        vec![
            Answer::Dark { ok: true },
            Answer::Light { led: 1, key: "Esc".into(), seen: Seen::This },
            Answer::Colour { sent: Colour::Red, seen: S::Red },
            Answer::Colour { sent: Colour::Green, seen: S::Green },
            Answer::Colour { sent: Colour::Blue, seen: S::Blue },
            Answer::Colour { sent: Colour::White, seen: S::White },
            Answer::Returned { seen: Returned::Yes },
        ]
    }

    fn report(a: Vec<Answer>, notes: &str) -> Result<Report, Vec<String>> {
        Report::new("0.5.0", "windows", "2026-12-22".into(), device(), a, notes.into())
    }

    #[test]
    fn the_outcome_follows_from_the_answers() {
        assert_eq!(report(good(), "").unwrap().outcome, Outcome::FirstLight);
        let mut all = good();
        all.push(Answer::Light { led: 2, key: "F1".into(), seen: Seen::This });
        assert_eq!(report(all.clone(), "").unwrap().outcome, Outcome::FullMap);
        all.push(Answer::Light { led: 3, key: "F2".into(), seen: Seen::Another });
        assert_eq!(report(all, "").unwrap().outcome, Outcome::Problem);
        assert_eq!(report(good()[..3].to_vec(), "").unwrap().outcome, Outcome::Incomplete);
        let swapped = vec![Answer::Colour { sent: Colour::Red, seen: ColourSeen::Blue }];
        assert_eq!(report(swapped, "").unwrap().outcome, Outcome::Problem);
    }

    #[test]
    fn a_report_round_trips_and_a_changed_outcome_is_noticed() {
        let r = report(good(), "Bought in 2021.").unwrap();
        let text = serde_json::to_string_pretty(&r).unwrap();
        assert_eq!(Report::parse(&text).unwrap(), r);
        assert!(Report::parse(&text.replace("first_light", "full_map")).is_err());
        assert!(Report::parse(&text.replace("\"notes\"", "\"serial\": \"A1\", \"notes\"")).is_err(), "unknown fields are refused");
    }

    #[test]
    fn anything_that_identifies_the_sender_is_refused() {
        for bad in ["see C:\\Users\\someone\\log.txt", "/home/someone", "mail me: a@b.example", "USB\\VID_046D&PID_C33F\\123"] {
            assert!(report(good(), bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_published_schema_names_the_same_fields() {
        let schema: serde_json::Value = serde_json::from_str(include_str!("../../../community-kit/schemas/compatibility-report.schema.json")).unwrap();
        let mut all = report(good(), "x").unwrap();
        all.device.firmware = Some("1".into());
        let v = serde_json::to_value(all).unwrap();
        let names = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<BTreeSet<_>>();
        assert_eq!(names(&v), names(&schema["properties"]));
        assert_eq!(names(&v["device"]), names(&schema["properties"]["device"]["properties"]));
    }
}
