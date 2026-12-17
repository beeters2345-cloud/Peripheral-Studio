//! Small system helpers shared by the platform installers.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::report::Reporter;

/// Free bytes on the drive that holds `path` (or its nearest existing parent).
pub fn free_space(path: &Path) -> Option<u64> {
    let mut p = path.to_path_buf();
    while !p.exists() {
        p = p.parent()?.to_path_buf();
    }
    free_space_of(&p)
}

fn free_space_of(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut avail = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(avail)
}

/// Whether files can be created in `dir` (created if missing; nothing is left behind).
pub fn writable(dir: &Path) -> bool {
    let existed = dir.exists();
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".ps-write-test-{}", std::process::id()));
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    if !existed {
        let _ = std::fs::remove_dir(dir);
    }
    ok
}

/// A command with no console window (Windows) and captured output.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.stdin(Stdio::null());
    c
}

/// Runs a command, copying its output into the installation details as it arrives and calling
/// `tick` about five times a second while it runs (for measured progress). Returns the exit code.
pub fn run(mut cmd: Command, rep: &Reporter, tick: &mut dyn FnMut()) -> Result<i32, String> {
    rep.line(&format!("Running {:?}", cmd));
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("Could not start {:?}: {e}", cmd.get_program()))?;
    let mut readers = Vec::new();
    for out in [child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let rep = rep.clone();
        readers.push(std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let t = line.trim();
                if !t.is_empty() {
                    rep.line(&format!("  {t}"));
                }
            }
        }));
    }
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                tick();
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    for r in readers {
        let _ = r.join();
    }
    let code = status.code().unwrap_or(-1);
    rep.line(&format!("Exit code {code}"));
    Ok(code)
}

/// Whether a program with this executable file name is running.
pub fn running(exe_name: &str) -> bool {
    let out = command("tasklist").args(["/FI", &format!("IMAGENAME eq {exe_name}"), "/FO", "CSV", "/NH"]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&format!("\"{}\"", exe_name.to_lowercase()))).unwrap_or(false)
}

/// Waits until no `exe_name` process is left, up to `limit`.
pub fn wait_gone(exe_name: &str, limit: Duration) -> bool {
    let t = std::time::Instant::now();
    while t.elapsed() < limit {
        if !running(exe_name) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    !running(exe_name)
}

pub fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1e6)
}
