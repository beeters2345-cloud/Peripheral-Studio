//! The installer's payload: the files it installs, packed into one blob that is embedded in the
//! Windows installer and shipped beside the Linux and macOS ones.
//!
//! Layout (all integers little-endian):
//!
//! ```text
//! "PSPAYLD1"
//! u32 manifest length, manifest JSON (version, platform, sizes; see `Manifest`)
//! u32 entry count
//! per entry: u16 name length, name (UTF-8, '/'-separated, relative), u32 unix mode,
//!            u64 size, u64 compressed size, [u8; 32] SHA-256 of the file, deflate data
//! ```
//!
//! Every file is checked against its SHA-256 as it is written; a damaged payload is reported,
//! never installed. Progress is counted in real bytes written.

use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAGIC: &[u8; 8] = b"PSPAYLD1";

/// What the payload contains, written by the packer from the release build.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Manifest {
    /// The Peripheral Studio version inside ("0.2.0").
    pub version: String,
    /// "windows", "linux" or "macos".
    pub platform: String,
    /// Architectures the files run on ("x86_64", "aarch64"; both for a universal macOS app).
    pub archs: Vec<String>,
    /// Bytes on disk after installation, per installation method ("standard", "portable",
    /// "appimage", "deb", "rpm", "app").
    pub installed_size: std::collections::BTreeMap<String, u64>,
    /// When the payload was packed (seconds since 1970), for the log.
    pub packed_at: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub mode: u32,
    pub size: u64,
    pub compressed: u64,
    pub sha256: [u8; 32],
    /// Where the compressed data starts in the payload.
    offset: usize,
}

#[derive(Debug)]
pub struct Payload<'a> {
    pub manifest: Manifest,
    pub entries: Vec<Entry>,
    data: &'a [u8],
}

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(|| bad("the installer's files are cut short (damaged download)"))?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

/// A relative path with no `..`, no root and no drive: entries can never write outside the
/// folder they are extracted to.
pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('\\')
        && !name.contains(':')
        && Path::new(name).components().all(|c| matches!(c, Component::Normal(_)))
}

impl<'a> Payload<'a> {
    /// Reads the table of contents (does not decompress anything).
    pub fn parse(data: &'a [u8]) -> io::Result<Self> {
        let mut c = Cursor { b: data, at: 0 };
        if c.take(8)? != MAGIC {
            return Err(bad("this is not a Peripheral Studio installer payload"));
        }
        let mlen = c.u32()? as usize;
        let manifest: Manifest = serde_json::from_slice(c.take(mlen)?).map_err(|e| bad(format!("the payload's manifest is damaged: {e}")))?;
        let count = c.u32()?;
        let mut entries = Vec::with_capacity(count.min(4096) as usize);
        for _ in 0..count {
            let nlen = c.u16()? as usize;
            let name = std::str::from_utf8(c.take(nlen)?).map_err(|_| bad("a file name in the payload is not UTF-8"))?.to_string();
            if !safe_name(&name) {
                return Err(bad(format!("unsafe file name in the payload: {name}")));
            }
            let mode = c.u32()?;
            let size = c.u64()?;
            let compressed = c.u64()?;
            let sha256: [u8; 32] = c.take(32)?.try_into().unwrap();
            let offset = c.at;
            c.take(usize::try_from(compressed).map_err(|_| bad("entry too large"))?)?;
            entries.push(Entry { name, mode, size, compressed, sha256, offset });
        }
        Ok(Self { manifest, entries, data })
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Entries under a folder prefix ("windows/portable/").
    pub fn under<'s>(&'s self, prefix: &'s str) -> impl Iterator<Item = &'s Entry> + 's {
        self.entries.iter().filter(move |e| e.name.starts_with(prefix))
    }

    /// Total uncompressed bytes of some entries.
    pub fn total<'e>(entries: impl IntoIterator<Item = &'e Entry>) -> u64 {
        entries.into_iter().map(|e| e.size).sum()
    }

    /// Decompresses one entry into `out`, checking its SHA-256. `progress(n)` is called with
    /// the bytes written since the last call; `keep_going()` returning false stops early.
    pub fn extract_to(&self, e: &Entry, out: &mut impl Write, progress: &mut dyn FnMut(u64), keep_going: &dyn Fn() -> bool) -> io::Result<()> {
        let comp = &self.data[e.offset..e.offset + e.compressed as usize];
        let mut dec = DeflateDecoder::new(comp);
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        let mut written = 0u64;
        loop {
            if !keep_going() {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
            }
            let n = dec.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            written += n as u64;
            progress(n as u64);
        }
        if written != e.size || hash.finalize().as_slice() != e.sha256 {
            return Err(bad(format!("{} failed its integrity check (damaged download); nothing was installed from it", e.name)));
        }
        Ok(())
    }

    /// Extracts entries under `prefix` into `dir` (prefix removed), creating folders and keeping
    /// unix permissions. Files are written as `name.part` and renamed once verified.
    pub fn extract_dir(&self, prefix: &str, dir: &Path, progress: &mut dyn FnMut(u64), keep_going: &dyn Fn() -> bool) -> io::Result<Vec<PathBuf>> {
        let mut done = Vec::new();
        for e in self.under(prefix) {
            let rel = &e.name[prefix.len()..];
            if rel.is_empty() {
                continue;
            }
            let target = dir.join(rel);
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p)?;
            }
            let part = target.with_file_name(format!("{}.part", target.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
            let mut f = std::io::BufWriter::new(std::fs::File::create(&part)?);
            let r = self.extract_to(e, &mut f, progress, keep_going).and_then(|_| f.flush());
            drop(f);
            if let Err(err) = r {
                let _ = std::fs::remove_file(&part);
                return Err(err);
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if e.mode != 0 {
                    std::fs::set_permissions(&part, std::fs::Permissions::from_mode(e.mode & 0o7777))?;
                }
            }
            if target.exists() {
                std::fs::remove_file(&target)?;
            }
            std::fs::rename(&part, &target)?;
            done.push(target);
        }
        Ok(done)
    }
}

/// One file to pack.
pub struct Source {
    pub name: String,
    pub path: PathBuf,
    pub mode: u32,
}

/// Writes a payload. Returns (entries, total uncompressed bytes).
pub fn pack(manifest: &Manifest, files: &[Source], out: &mut impl Write) -> io::Result<(usize, u64)> {
    out.write_all(MAGIC)?;
    let m = serde_json::to_vec(manifest).map_err(io::Error::other)?;
    out.write_all(&(m.len() as u32).to_le_bytes())?;
    out.write_all(&m)?;
    out.write_all(&(files.len() as u32).to_le_bytes())?;
    let mut total = 0u64;
    for f in files {
        if !safe_name(&f.name) {
            return Err(bad(format!("unsafe name: {}", f.name)));
        }
        let raw = std::fs::read(&f.path)?;
        let sha: [u8; 32] = Sha256::digest(&raw).into();
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
        enc.write_all(&raw)?;
        let comp = enc.finish()?;
        out.write_all(&(f.name.len() as u16).to_le_bytes())?;
        out.write_all(f.name.as_bytes())?;
        out.write_all(&f.mode.to_le_bytes())?;
        out.write_all(&(raw.len() as u64).to_le_bytes())?;
        out.write_all(&(comp.len() as u64).to_le_bytes())?;
        out.write_all(&sha)?;
        out.write_all(&comp)?;
        total += raw.len() as u64;
    }
    Ok((files.len(), total))
}

/// Every file under `root`, named `prefix` + its relative path with '/' separators.
pub fn collect_dir(root: &Path, prefix: &str) -> io::Result<Vec<Source>> {
    fn walk(base: &Path, dir: &Path, prefix: &str, out: &mut Vec<Source>) -> io::Result<()> {
        let mut items: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            let p = e.path();
            let ft = e.file_type()?;
            if ft.is_symlink() {
                return Err(bad(format!("symbolic links are not supported in payloads: {}", p.display())));
            }
            if ft.is_dir() {
                walk(base, &p, prefix, out)?;
            } else {
                let rel = p.strip_prefix(base).map_err(io::Error::other)?;
                let name = format!("{prefix}{}", rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"));
                #[cfg(unix)]
                let mode = {
                    use std::os::unix::fs::PermissionsExt;
                    e.metadata()?.permissions().mode()
                };
                #[cfg(not(unix))]
                let mode = 0o644;
                out.push(Source { name, path: p, mode });
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, prefix, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ps-payload-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample(tag: &str) -> (PathBuf, Vec<u8>) {
        let d = tmp(tag);
        std::fs::create_dir_all(d.join("src/sub dir")).unwrap();
        std::fs::write(d.join("src/a.txt"), b"hello").unwrap();
        // Non-ASCII names and spaces survive.
        std::fs::write(d.join("src/sub dir/\u{fc}ber.bin"), vec![7u8; 300_000]).unwrap();
        let files = collect_dir(&d.join("src"), "app/").unwrap();
        let m = Manifest { version: "1.2.3".into(), platform: "windows".into(), archs: vec!["x86_64".into()], ..Default::default() };
        let mut blob = Vec::new();
        let (n, total) = pack(&m, &files, &mut blob).unwrap();
        assert_eq!(n, 2);
        assert_eq!(total, 300_005);
        (d, blob)
    }

    #[test]
    fn round_trip_with_progress() {
        let (d, blob) = sample("rt");
        let p = Payload::parse(&blob).unwrap();
        assert_eq!(p.manifest.version, "1.2.3");
        assert_eq!(Payload::total(p.under("app/")), 300_005);
        let mut seen = 0u64;
        let out = d.join("out with space");
        let files = p.extract_dir("app/", &out, &mut |n| seen += n, &|| true).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(seen, 300_005, "progress counts every byte written, once");
        assert_eq!(std::fs::read(out.join("a.txt")).unwrap(), b"hello");
        assert_eq!(std::fs::read(out.join("sub dir/\u{fc}ber.bin")).unwrap().len(), 300_000);
        assert!(!out.join("a.txt.part").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn damaged_payloads_are_refused() {
        let (d, blob) = sample("bad");
        // Truncated.
        assert!(Payload::parse(&blob[..blob.len() - 10]).is_err());
        // Wrong magic.
        let mut b = blob.clone();
        b[0] = b'X';
        assert!(Payload::parse(&b).is_err());
        // A flipped byte inside a file's data: parsing succeeds, extraction fails the checksum
        // and leaves no file behind.
        let mut b = blob.clone();
        let last = b.len() - 5;
        b[last] ^= 0xff;
        let p = Payload::parse(&b).unwrap();
        let out = d.join("out");
        let r = p.extract_dir("app/", &out, &mut |_| {}, &|| true);
        assert!(r.is_err());
        assert!(!out.join("sub dir/\u{fc}ber.bin").exists());
        assert!(!out.join("sub dir/\u{fc}ber.bin.part").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cancelling_stops_and_cleans_up() {
        let (d, blob) = sample("cancel");
        let p = Payload::parse(&blob).unwrap();
        let out = d.join("out");
        let r = p.extract_dir("app/", &out, &mut |_| {}, &|| false);
        assert_eq!(r.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert!(std::fs::read_dir(&out).map(|r| r.flatten().all(|e| e.path().is_dir())).unwrap_or(true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn names_cannot_escape_the_target() {
        assert!(safe_name("app/a.txt"));
        assert!(!safe_name("../a.txt"));
        assert!(!safe_name("/etc/passwd"));
        assert!(!safe_name("C:/x"));
        assert!(!safe_name("a\\b"));
        assert!(!safe_name(""));
    }
}
