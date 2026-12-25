use super::*;
use Connection::*;

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn dir() -> Dir {
    let d = std::env::temp_dir().join(format!("ps-identity-{}-{}", std::process::id(), ps_profiles::new_id()));
    std::fs::create_dir_all(&d).unwrap();
    Dir(d)
}

fn naga(c: Connection, place: &str, unit: Option<&str>) -> Seen {
    let pid = match c {
        Wired => 0x8F,
        Receiver => 0x90,
        Bluetooth => 0x92,
    };
    Seen { id: place.into(), model: "razer-naga-pro".into(), name: "Razer Naga Pro".into(), kind: DeviceKind::Mouse, connection: c, vid: 0x1532, pid, usb_serial: Some("000000000000".into()), unit: unit.map(Into::into) }
}

const A: &str = "PM2143H01234567";
const B: &str = "PM2143H07654321";

fn setting(d: &Dir, uuid: &str, v: &str) {
    let p = d.0.join("devices").join(uuid);
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("buttons.json"), v).unwrap();
}

fn read(d: &Dir, uuid: &str) -> Option<String> {
    std::fs::read_to_string(d.0.join("devices").join(uuid).join("buttons.json")).ok()
}

#[test]
fn the_same_serial_number_is_one_device_on_every_connection() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let w = r.observe(&[naga(Wired, "usb1", Some(A))], &[]);
    let x = r.observe(&[naga(Receiver, "usb2", Some(A))], &[]);
    assert_eq!(w.uuid["usb1"], x.uuid["usb2"]);
    assert!(x.questions.is_empty());
    let both = r.observe(&[naga(Wired, "usb1", Some(A)), naga(Receiver, "usb2", Some(A))], &[]);
    assert_eq!(both.uuid["usb1"], both.uuid["usb2"]);
    assert_eq!(r.devices().len(), 1);
}

#[test]
fn the_same_model_is_only_a_question_and_yes_is_remembered() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let first = r.observe(&[naga(Wired, "usb1", None)], &[]).uuid["usb1"].clone();
    r.rename(&first, "Desk mouse").unwrap();
    setting(&d, &first, "mine");
    let o = r.observe(&[naga(Bluetooth, "bt1", None)], &[]);
    assert_ne!(o.uuid["bt1"], first, "nothing is shared before the owner answers");
    let q = &o.questions[0];
    assert_eq!((q.candidates.len(), q.candidates[0].name.as_str()), (1, "Desk mouse"));
    r.link(&q.key, &first).unwrap();
    // Restart, reconnect, both at once: no more questions.
    let mut r = Registry::open(&d.0);
    for seen in [vec![naga(Bluetooth, "bt1", None)], vec![naga(Wired, "usb1", None)], vec![naga(Wired, "usb1", None), naga(Bluetooth, "bt1", None)]] {
        let o = r.observe(&seen, &[]);
        assert!(o.questions.is_empty());
        assert!(o.uuid.values().all(|u| *u == first));
    }
    assert_eq!(read(&d, &first).as_deref(), Some("mine"));
}

#[test]
fn no_is_remembered_and_can_be_changed_by_hand() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let first = r.observe(&[naga(Wired, "usb1", None)], &[]).uuid["usb1"].clone();
    let o = r.observe(&[naga(Receiver, "usb2", None)], &[]);
    r.reject(&o.questions[0].key).unwrap();
    let mut r = Registry::open(&d.0);
    let o = r.observe(&[naga(Wired, "usb1", None), naga(Receiver, "usb2", None)], &[]);
    assert!(o.questions.is_empty());
    assert_ne!(o.uuid["usb1"], o.uuid["usb2"]);
    r.merge(&first, &o.uuid["usb2"]).unwrap();
    let o = r.observe(&[naga(Wired, "usb1", None), naga(Receiver, "usb2", None)], &[]);
    assert_eq!(o.uuid["usb1"], o.uuid["usb2"]);
}

#[test]
fn identical_mice_stay_apart() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    // Two on the same kind of connection at once are two, without a question.
    let o = r.observe(&[naga(Wired, "usb1", None), naga(Wired, "usb2", None)], &[]);
    assert!(o.questions.is_empty());
    assert_ne!(o.uuid["usb1"], o.uuid["usb2"]);
    // A receiver could belong to either: the owner chooses.
    let o2 = r.observe(&[naga(Wired, "usb1", None), naga(Wired, "usb2", None), naga(Receiver, "usb3", None)], &[]);
    assert_eq!(o2.questions[0].candidates.len(), 2);
    r.link(&o2.questions[0].key, &o.uuid["usb2"]).unwrap();
    let o3 = r.observe(&[naga(Receiver, "usb3", None)], &[]);
    assert_eq!(o3.uuid["usb3"], o.uuid["usb2"]);
}

#[test]
fn another_unit_in_the_same_port_is_not_the_first_one() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let a = r.observe(&[naga(Wired, "usb1", Some(A))], &[]).uuid["usb1"].clone();
    let o = r.observe(&[naga(Wired, "usb1", Some(B))], &[]);
    assert_ne!(o.uuid["usb1"], a);
    assert!(o.questions.is_empty(), "their own numbers differ over the same cable");
    // And the first is recognised in any port.
    assert_eq!(r.observe(&[naga(Wired, "usb9", Some(A))], &[]).uuid["usb9"], a);
}

#[test]
fn a_serial_number_shared_by_two_present_units_proves_nothing() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let o = r.observe(&[naga(Wired, "usb1", Some(A)), naga(Wired, "usb2", Some(A))], &[]);
    assert_ne!(o.uuid["usb1"], o.uuid["usb2"]);
}

#[test]
fn a_question_answers_itself_once_the_serial_number_can_be_read() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let a = r.observe(&[naga(Wired, "usb1", Some(A))], &[]).uuid["usb1"].clone();
    assert_eq!(r.observe(&[naga(Receiver, "usb2", None)], &[]).questions.len(), 1);
    let o = r.observe(&[naga(Receiver, "usb2", Some(A))], &[]);
    assert!(o.questions.is_empty());
    assert_eq!(o.uuid["usb2"], a);
}

#[test]
fn a_wrong_link_can_be_undone_with_both_configurations() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let a = r.observe(&[naga(Wired, "usb1", None)], &[]).uuid["usb1"].clone();
    setting(&d, &a, "a");
    let o = r.observe(&[naga(Receiver, "usb2", None)], &[]);
    let b = o.uuid["usb2"].clone();
    setting(&d, &b, "b");
    r.link(&o.questions[0].key, &a).unwrap();
    assert_eq!((read(&d, &a).as_deref(), read(&d, &b)), (Some("a"), None));
    setting(&d, &a, "changed after the link");
    let id = r.history()[0].id.clone();
    r.undo(&id).unwrap();
    let mut r = Registry::open(&d.0);
    let o = r.observe(&[naga(Wired, "usb1", None), naga(Receiver, "usb2", None)], &[]);
    assert_eq!((o.uuid["usb1"].as_str(), o.uuid["usb2"].as_str()), (a.as_str(), b.as_str()));
    assert!(o.questions.is_empty(), "undoing is an answer");
    assert_eq!((read(&d, &a).as_deref(), read(&d, &b).as_deref()), (Some("a"), Some("b")));
    let kept = d.0.join("backups/devices").join(format!("{id}-undone")).join(&a).join("buttons.json");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "changed after the link");
}

#[test]
fn a_merge_keeps_backups_and_later_changes_are_undone_first() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let o = r.observe(&[naga(Wired, "usb1", None), naga(Receiver, "usb2", None)], &["razer-naga-pro".into()]);
    assert!(o.questions.is_empty(), "\"I have two\" from before this registry is kept");
    let (a, b) = (o.uuid["usb1"].clone(), o.uuid["usb2"].clone());
    setting(&d, &b, "only b has settings");
    r.merge(&a, &b).unwrap();
    assert_eq!(read(&d, &a).as_deref(), Some("only b has settings"), "nothing the owner made is lost");
    let key = r.device(&a).unwrap().links[1].key.clone();
    let c = r.unlink(&key).unwrap();
    assert_eq!(read(&d, &c).as_deref(), Some("only b has settings"));
    let ids: Vec<String> = r.history().iter().map(|u| u.id.clone()).collect();
    assert!(r.undo(&ids[0]).is_err());
    r.undo(&ids[1]).unwrap();
    r.undo(&ids[0]).unwrap();
    assert_eq!((r.devices().len(), read(&d, &b).as_deref()), (2, Some("only b has settings")));
}

#[test]
fn a_connection_in_use_cannot_be_forgotten_and_models_never_mix() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    let v2 = Seen { model: "razer-naga-v2-pro".into(), pid: 0xA7, ..naga(Wired, "usb2", None) };
    let o = r.observe(&[naga(Wired, "usb1", None), v2], &[]);
    let key = r.device(&o.uuid["usb1"]).unwrap().links[0].key.clone();
    assert!(r.forget(&key).is_err());
    assert!(r.merge(&o.uuid["usb1"], &o.uuid["usb2"]).is_err());
    r.observe(&[], &[]);
    r.forget(&key).unwrap();
    assert_eq!(r.devices().len(), 1);
}

#[test]
fn serial_numbers_are_not_written_down() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    r.observe(&[naga(Wired, "USB\\VID_1532&PID_008F\\5&1A2B", Some(A))], &[]);
    let t = std::fs::read_to_string(d.0.join("devices/identity.json")).unwrap();
    assert!(!t.contains(A) && !t.contains("1A2B"));
    assert_eq!(usable_serial("000000000000"), None);
    assert_eq!(usable_serial("123456789ABC"), None);
    assert!(usable_serial(A).is_some());
}

#[test]
fn a_damaged_registry_is_set_aside() {
    let d = dir();
    std::fs::create_dir_all(d.0.join("devices")).unwrap();
    std::fs::write(d.0.join("devices/identity.json"), "{ half").unwrap();
    let mut r = Registry::open(&d.0);
    r.observe(&[naga(Wired, "usb1", None)], &[]);
    assert_eq!(std::fs::read_to_string(d.0.join("devices/identity.damaged.json")).unwrap(), "{ half");
}

#[test]
fn an_earlier_versions_answer_of_two_devices_is_kept() {
    let d = dir();
    let mut r = Registry::open(&d.0);
    // Version 0.4 stored "I have several of these" per model; it is not asked again.
    let two = ["razer-naga-pro".to_string()];
    let o = r.observe(&[naga(Wired, "usb1", None), naga(Receiver, "usb2", None)], &two);
    assert_ne!(o.uuid["usb1"], o.uuid["usb2"]);
    assert!(o.questions.is_empty());
    let mut r = Registry::open(&d.0);
    assert!(r.observe(&[naga(Wired, "usb1", None), naga(Receiver, "usb2", None)], &[]).questions.is_empty());
}
