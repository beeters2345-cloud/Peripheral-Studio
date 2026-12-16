//! Versioned user data with safe, repeatable migrations.
//!
//! `schema.json` in the data root records the data layout version. At start-up
//! [`prepare`] compares it with [`CURRENT`]. Before the first migration step runs, the whole
//! data folder (minus caches and earlier backups) is copied to
//! `backups/schema-<from>-<unix time>`. Each step then runs and the version is written after
//! it, so an interrupted run resumes at the step that did not finish. Steps must be idempotent.
//! New optional fields never need a step: every stored type uses `#[serde(default)]`.
//!
//! Data written by an older development build (no `schema.json`) is layout 1.
//! Data from a newer version than this build is left untouched and reported, never downgraded.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The data layout this build writes.
pub const CURRENT: u32 = 1;

/// A migration step from `from` to `from + 1`.
pub struct Step {
    pub from: u32,
    pub label: &'static str,
    pub run: fn(&Path) -> Result<(), String>,
}

/// The real steps. Empty while the layout is still at 1.
pub const STEPS: &[Step] = &[];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct SchemaFile {
    schema: u32,
    #[serde(default)]
    written_by: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Report {
    pub from: u32,
    pub to: u32,
    pub steps: Vec<String>,
    pub backup: Option<PathBuf>,
    /// The data comes from a newer Peripheral Studio; it was left untouched.
    pub newer_data: bool,
}

/// Folders never copied into a backup.
const SKIP: &[&str] = &["backups", "cache", "extensions-cache"];

fn read_version(root: &Path) -> u32 {
    match std::fs::read(root.join("schema.json")) {
        Ok(b) => serde_json::from_slice::<SchemaFile>(&b).map(|s| s.schema).unwrap_or(1),
        Err(_) => 1,
    }
}

fn write_version(root: &Path, v: u32, by: &str) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join("schema.json.tmp");
    let body = serde_json::to_vec_pretty(&SchemaFile { schema: v, written_by: by.to_string() }).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, root.join("schema.json")).map_err(|e| e.to_string())
}

/// Copies `src` into `dst`, skipping [`SKIP`] at the top level.
pub fn copy_tree(src: &Path, dst: &Path, top: bool) -> std::io::Result<u64> {
    let mut n = 0;
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let name = e.file_name();
        if top && SKIP.iter().any(|s| name == *s) {
            continue;
        }
        let ty = e.file_type()?;
        if ty.is_dir() {
            n += copy_tree(&e.path(), &dst.join(&name), false)?;
        } else if ty.is_file() {
            std::fs::copy(e.path(), dst.join(&name))?;
            n += 1;
        }
    }
    Ok(n)
}

/// Copies the data folder to `backups/<label>-<unix time>` and keeps the newest `keep` backups
/// with that label. Returns the backup folder.
pub fn backup(root: &Path, label: &str, keep: usize) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dir = root.join("backups").join(format!("{label}-{stamp}"));
    copy_tree(root, &dir, true).map_err(|e| format!("backup failed: {e}"))?;
    let prefix = format!("{label}-");
    if let Ok(rd) = std::fs::read_dir(root.join("backups")) {
        let mut old: Vec<PathBuf> = rd
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
            .map(|e| e.path())
            .collect();
        old.sort_by_key(|p| p.file_name().and_then(|n| n.to_str()).and_then(|n| n.rsplit('-').next()).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0));
        while old.len() > keep {
            let _ = std::fs::remove_dir_all(old.remove(0));
        }
    }
    Ok(dir)
}

/// Brings the data folder to [`CURRENT`] using [`STEPS`].
pub fn prepare(root: &Path, app_version: &str, progress: impl FnMut(usize, usize, &str)) -> Result<Report, String> {
    run(root, app_version, STEPS, CURRENT, progress)
}

/// [`prepare`] with explicit steps, for tests.
pub fn run(root: &Path, by: &str, steps: &[Step], target: u32, mut progress: impl FnMut(usize, usize, &str)) -> Result<Report, String> {
    let had_data = root.is_dir() && std::fs::read_dir(root).map(|mut r| r.next().is_some()).unwrap_or(false);
    let from = if had_data { read_version(root) } else { target };
    let mut report = Report { from, to: from, steps: Vec::new(), backup: None, newer_data: from > target };
    if from > target {
        return Ok(report);
    }
    let todo: Vec<&Step> = steps.iter().filter(|s| s.from >= from && s.from < target).collect();
    if !todo.is_empty() {
        report.backup = Some(backup(root, &format!("schema-{from}"), 5)?);
    }
    let total = todo.len();
    for (i, s) in todo.iter().enumerate() {
        progress(i, total, s.label);
        (s.run)(root).map_err(|e| format!("{} failed: {e}. Your data was backed up first and is unchanged in the backup.", s.label))?;
        write_version(root, s.from + 1, by)?;
        report.to = s.from + 1;
        report.steps.push(s.label.to_string());
    }
    progress(total, total, "done");
    if read_version(root) != target || !root.join("schema.json").is_file() {
        write_version(root, target, by)?;
    }
    report.to = target;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ps-schema-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn add_field(root: &Path) -> Result<(), String> {
        let p = root.join("settings.json");
        let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        v["migrated"] = serde_json::json!(true);
        std::fs::write(&p, serde_json::to_vec(&v).unwrap()).map_err(|e| e.to_string())
    }

    fn fail(_: &Path) -> Result<(), String> {
        Err("boom".into())
    }

    const STEPS2: &[Step] = &[Step { from: 1, label: "Add field", run: add_field }];

    #[test]
    fn development_data_without_schema_is_layout_one_and_is_kept() {
        let d = tmp("dev");
        std::fs::write(d.join("settings.json"), r#"{"permitted":["asus-tuf-a14"]}"#).unwrap();
        let r = run(&d, "test", &[], 1, |_, _, _| {}).unwrap();
        assert_eq!((r.from, r.to, r.backup.is_none()), (1, 1, true));
        assert_eq!(std::fs::read_to_string(d.join("settings.json")).unwrap(), r#"{"permitted":["asus-tuf-a14"]}"#);
        assert_eq!(read_version(&d), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_step_backs_up_first_runs_once_and_is_repeatable() {
        let d = tmp("step");
        std::fs::write(d.join("settings.json"), r#"{"a":1}"#).unwrap();
        std::fs::create_dir_all(d.join("cache")).unwrap();
        std::fs::write(d.join("cache").join("big.bin"), "x").unwrap();
        let mut seen = Vec::new();
        let r = run(&d, "test", STEPS2, 2, |i, n, l| seen.push((i, n, l.to_string()))).unwrap();
        assert_eq!((r.from, r.to), (1, 2));
        let b = r.backup.unwrap();
        assert_eq!(std::fs::read_to_string(b.join("settings.json")).unwrap(), r#"{"a":1}"#, "backup holds the original");
        assert!(!b.join("cache").exists(), "caches are not backed up");
        assert_eq!(seen.first().unwrap(), &(0, 1, "Add field".to_string()));
        assert!(std::fs::read_to_string(d.join("settings.json")).unwrap().contains("migrated"));
        // A second start does nothing.
        let again = run(&d, "test", STEPS2, 2, |_, _, _| {}).unwrap();
        assert!(again.steps.is_empty() && again.backup.is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_failed_step_keeps_the_old_version_and_the_backup() {
        let d = tmp("fail");
        std::fs::write(d.join("settings.json"), "{}").unwrap();
        let steps = [Step { from: 1, label: "Broken", run: fail }];
        let e = run(&d, "test", &steps, 2, |_, _, _| {}).unwrap_err();
        assert!(e.contains("backed up"));
        assert_eq!(read_version(&d), 1);
        assert_eq!(std::fs::read_dir(d.join("backups")).unwrap().count(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn newer_data_is_never_downgraded() {
        let d = tmp("newer");
        write_version(&d, 9, "future").unwrap();
        let r = run(&d, "test", STEPS2, 2, |_, _, _| {}).unwrap();
        assert!(r.newer_data);
        assert_eq!(read_version(&d), 9);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn backups_are_pruned_per_label() {
        let d = tmp("prune");
        std::fs::write(d.join("a.json"), "{}").unwrap();
        for i in 0..4 {
            std::fs::create_dir_all(d.join("backups").join(format!("x-{i}"))).unwrap();
        }
        let newest = backup(&d, "x", 2).unwrap();
        assert_eq!(std::fs::read_dir(d.join("backups")).unwrap().count(), 2);
        assert!(newest.is_dir(), "the new backup is kept");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
