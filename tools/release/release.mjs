// Release helpers used by the GitHub Actions workflows. No dependencies (Node 22+).
//
//   node tools/release/release.mjs notes <version>                    → release notes (CHANGELOG section) to stdout
//   node tools/release/release.mjs manifest <version> <dir> <baseUrl> → latest.json for the updater, to stdout
//   node tools/release/release.mjs verify <latest.json> <dir> [pubkey] → checks every signature in a feed
//   node tools/release/release.mjs verify-file <file> <file.sig> [pubkey]
//   node tools/release/release.mjs split <latest.json> <outDir>      → one feed per operating system
//   node tools/release/release.mjs stage <version> <dir>             → update-<suffix> → update-<version>-<suffix>
//   node tools/release/release.mjs referenced <feed.json>...          → package names the feeds use
//   node tools/release/release.mjs newer <a> <b>                      → exit 0 when a is newer
//
// Signatures are minisign (as produced by `tauri signer sign`): Ed25519 over the BLAKE2b-512 hash
// of the file ("ED" prehashed), plus a global signature over the trusted comment, which carries
// the signed app version. The public key defaults to the one in app/src-tauri/tauri.conf.json.
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync, readdirSync, existsSync, mkdirSync, writeFileSync, renameSync } from "node:fs";
import { join } from "node:path";

const b64 = (s) => Buffer.from(s.trim(), "base64");
const lines = (s) => s.replace(/\r/g, "").split("\n").filter(Boolean);

export function changelogSection(text, version) {
  const out = [];
  let on = false;
  for (const l of text.split(/\r?\n/)) {
    if (l.startsWith("## ")) {
      if (on) break;
      on = l.slice(3).trim().replace(/^\[/, "").split(/[\] ]/)[0].replace(/^v/, "") === version.replace(/^v/, "");
      continue;
    }
    if (on) out.push(l);
  }
  return on || out.length ? out.join("\n").trim() : null;
}

function defaultPubkey() {
  return JSON.parse(readFileSync("app/src-tauri/tauri.conf.json", "utf8")).plugins.updater.pubkey;
}

function ed25519Key(raw32) {
  // SubjectPublicKeyInfo DER for Ed25519 + the raw 32-byte key.
  return createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), raw32]), format: "der", type: "spki" });
}

/** Verifies `data` against a Tauri/minisign signature. Returns the signed trusted comment. */
export function verifyMinisign(data, sigText, pubkeyText) {
  const pubLines = lines(b64(pubkeyText).toString("utf8"));
  const pk = b64(pubLines[pubLines.length - 1]);
  if (pk.length !== 42 || pk.toString("ascii", 0, 2) !== "Ed") throw new Error("not a minisign Ed25519 public key");
  const keyId = pk.subarray(2, 10), key = ed25519Key(pk.subarray(10));

  const sl = lines(b64(sigText).toString("utf8"));
  if (sl.length < 4 || !sl[0].startsWith("untrusted comment:") || !sl[2].startsWith("trusted comment: ")) throw new Error("malformed signature file");
  const sig = b64(sl[1]);
  if (sig.length !== 74) throw new Error("malformed signature");
  const alg = sig.toString("ascii", 0, 2);
  if (!sig.subarray(2, 10).equals(keyId)) throw new Error("signed with a different key");
  const message = alg === "ED" ? createHash("blake2b512").update(data).digest() : alg === "Ed" ? data : null;
  if (!message) throw new Error(`unknown signature algorithm ${alg}`);
  if (!verify(null, message, key, sig.subarray(10))) throw new Error("signature does not match the file");
  const trusted = sl[2].slice("trusted comment: ".length);
  const global = b64(sl[3]);
  if (!verify(null, Buffer.concat([sig.subarray(10), Buffer.from(trusted, "utf8")]), key, global)) throw new Error("trusted comment signature invalid");
  return trusted;
}

/** The version a signature is bound to (Tauri CLI `--app-version`), from the trusted comment. */
export function signedVersion(trusted) {
  const m = /(?:^|\t| )version:([^\t ]+)/.exec(trusted);
  return m ? m[1] : null;
}

// Updater target → the package it downloads. Packages live on the `update-feed` release (never
// among a version's public downloads) as `update-<version>-<suffix>`; people download
// PeripheralStudio-Setup.exe / .deb / .dmg instead.
const ASSETS = {
  "windows-x86_64-nsis": "windows-x64-setup.exe",
  "windows-x86_64": "windows-x64-setup.exe",
  "linux-x86_64-appimage": "linux-x64.AppImage",
  "linux-x86_64": "linux-x64.AppImage",
  "linux-x86_64-deb": "linux-amd64.deb",
  "linux-x86_64-rpm": "linux-x86_64.rpm",
  // One universal app for Apple silicon and Intel.
  "darwin-aarch64-app": "macos-universal.app.tar.gz",
  "darwin-aarch64": "macos-universal.app.tar.gz",
  "darwin-x86_64-app": "macos-universal.app.tar.gz",
  "darwin-x86_64": "macos-universal.app.tar.gz",
};

/** The file name of a version's update package on the `update-feed` release. */
export const updateFile = (version, suffix) => `update-${version.replace(/^v/, "")}-${suffix}`;

/** Renames the build's `update-<suffix>` packages (and signatures) to their versioned names. */
export function stagePackages(version, dir) {
  const names = [];
  for (const suffix of new Set(Object.values(ASSETS))) {
    for (const ext of ["", ".sig"]) {
      const from = join(dir, `update-${suffix}${ext}`);
      if (!existsSync(from)) continue;
      const to = join(dir, updateFile(version, suffix) + ext);
      renameSync(from, to);
      names.push(updateFile(version, suffix) + ext);
    }
  }
  return names;
}

export function manifest(version, dir, baseUrl, notes) {
  const platforms = {};
  for (const [target, suffix] of Object.entries(ASSETS)) {
    const file = updateFile(version, suffix);
    const sig = join(dir, `${file}.sig`);
    if (!existsSync(join(dir, file)) || !existsSync(sig)) continue;
    platforms[target] = { signature: readFileSync(sig, "utf8").trim(), url: `${baseUrl.replace(/\/$/, "")}/${encodeURIComponent(file)}` };
  }
  if (!Object.keys(platforms).length) throw new Error(`no signed packages in ${dir}`);
  return { version: version.replace(/^v/, ""), notes: notes ?? "", pub_date: new Date().toISOString().replace(/\.\d+Z$/, "Z"), platforms };
}

/** The package file names the given feeds point to (what pruning must keep). */
export function referenced(feeds) {
  const out = new Set();
  for (const f of feeds) for (const p of Object.values(f.platforms ?? {})) out.add(decodeURIComponent(p.url.split("/").pop()));
  return [...out].sort();
}

/** Splits a feed by operating system; only systems this release ships get a file. */
export function splitFeed(feed) {
  const out = {};
  const os = { windows: "windows", linux: "linux", darwin: "macos" };
  for (const [target, p] of Object.entries(feed.platforms ?? {})) {
    const name = os[target.split("-")[0]];
    if (!name) continue;
    (out[name] ??= { ...feed, platforms: {} }).platforms[target] = p;
    // 0.1.0 knows Windows and Linux only.
    if (name !== "macos") (out.legacy ??= { ...feed, platforms: {} }).platforms[target] = p;
  }
  return out;
}

/** a newer than b (semver; a pre-release is older than its release). */
export function newerVersion(a, b) {
  const parse = (v) => {
    const [core, pre] = v.replace(/^v/, "").split("-", 2);
    return { n: core.split(".").map(Number), pre: pre ?? null };
  };
  const x = parse(a), y = parse(b);
  for (let i = 0; i < 3; i++) if (x.n[i] !== y.n[i]) return x.n[i] > y.n[i];
  if (x.pre === y.pre) return false;
  if (x.pre === null) return true;
  if (y.pre === null) return false;
  const xs = x.pre.split("."), ys = y.pre.split(".");
  for (let i = 0; i < Math.max(xs.length, ys.length); i++) {
    if (xs[i] === undefined) return false;
    if (ys[i] === undefined) return true;
    const xn = /^\d+$/.test(xs[i]), yn = /^\d+$/.test(ys[i]);
    if (xn && yn && Number(xs[i]) !== Number(ys[i])) return Number(xs[i]) > Number(ys[i]);
    if (xn !== yn) return yn;
    if (xs[i] !== ys[i]) return xs[i] > ys[i];
  }
  return false;
}

function main() {
  const [cmd, ...a] = process.argv.slice(2);
  if (cmd === "notes") {
    const s = changelogSection(readFileSync("CHANGELOG.md", "utf8"), a[0]);
    if (!s) { console.error(`CHANGELOG.md has no section for ${a[0]}`); process.exit(1); }
    process.stdout.write(s + "\n");
  } else if (cmd === "manifest") {
    const notes = changelogSection(readFileSync("CHANGELOG.md", "utf8"), a[0]) ?? "";
    process.stdout.write(JSON.stringify(manifest(a[0], a[1], a[2], notes), null, 2) + "\n");
  } else if (cmd === "verify-file") {
    const t = verifyMinisign(readFileSync(a[0]), readFileSync(a[1], "utf8"), a[2] ?? defaultPubkey());
    console.log(`ok: ${a[0]} (${t})`);
  } else if (cmd === "verify") {
    // Every platform entry: the file in <dir> named like the URL, signed for the feed's version.
    const feed = JSON.parse(readFileSync(a[0], "utf8"));
    const pub = a[2] ?? defaultPubkey();
    const files = new Set(readdirSync(a[1]));
    let n = 0;
    for (const [target, p] of Object.entries(feed.platforms ?? {})) {
      if (!p.url.startsWith("https://")) throw new Error(`${target}: URL is not HTTPS`);
      const name = decodeURIComponent(p.url.split("/").pop());
      if (!files.has(name)) throw new Error(`${target}: ${name} is not in ${a[1]}`);
      const trusted = verifyMinisign(readFileSync(join(a[1], name)), p.signature, pub);
      const v = signedVersion(trusted);
      if (v !== feed.version) throw new Error(`${target}: signed for version ${v}, feed says ${feed.version}`);
      n++;
    }
    if (!n) throw new Error("feed has no platforms");
    console.log(`ok: ${n} signed packages for ${feed.version}`);
  } else if (cmd === "split") {
    // latest.json → <outDir>/{windows,linux,macos,legacy}.json (legacy: what 0.1.0 reads).
    const feed = JSON.parse(readFileSync(a[0], "utf8"));
    for (const [name, files] of Object.entries(splitFeed(feed))) {
      mkdirSync(a[1], { recursive: true });
      writeFileSync(join(a[1], `${name}.json`), JSON.stringify(files, null, 2) + "\n");
      console.log(`${name}.json: ${Object.keys(files.platforms).join(", ")}`);
    }
  } else if (cmd === "stage") {
    for (const n of stagePackages(a[0], a[1])) console.log(n);
  } else if (cmd === "referenced") {
    const feeds = a.filter((f) => existsSync(f)).map((f) => JSON.parse(readFileSync(f, "utf8")));
    for (const n of referenced(feeds)) console.log(n);
  } else if (cmd === "newer") {
    process.exit(newerVersion(a[0], a[1]) ? 0 : 1);
  } else {
    console.error("usage: notes | manifest | verify | verify-file | split | stage | referenced | newer");
    process.exit(2);
  }
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replace(/\\/g, "/").split("/").pop())) {
  try { main(); } catch (e) { console.error(String(e.message ?? e)); process.exit(1); }
}
