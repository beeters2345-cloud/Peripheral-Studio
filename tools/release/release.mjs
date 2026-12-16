// Release helpers used by the GitHub Actions workflows. No dependencies (Node 22+).
//
//   node tools/release/release.mjs notes <version>                    → release notes (CHANGELOG section) to stdout
//   node tools/release/release.mjs manifest <version> <dir> <baseUrl> → latest.json for the updater, to stdout
//   node tools/release/release.mjs verify <latest.json> <dir> [pubkey] → checks every signature in a feed
//   node tools/release/release.mjs verify-file <file> <file.sig> [pubkey]
//
// Signatures are minisign (as produced by `tauri signer sign`): Ed25519 over the BLAKE2b-512 hash
// of the file ("ED" prehashed), plus a global signature over the trusted comment, which carries
// the signed app version. The public key defaults to the one in app/src-tauri/tauri.conf.json.
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync, readdirSync, existsSync } from "node:fs";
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

const ASSETS = {
  "windows-x86_64-nsis": "PeripheralStudio-Setup-x64.exe",
  "windows-x86_64": "PeripheralStudio-Setup-x64.exe",
  "linux-x86_64-appimage": "PeripheralStudio-Linux-Beta-x64.AppImage",
  "linux-x86_64": "PeripheralStudio-Linux-Beta-x64.AppImage",
  "linux-x86_64-deb": "PeripheralStudio-Linux-Beta-amd64.deb",
  "linux-x86_64-rpm": "PeripheralStudio-Linux-Beta-x86_64.rpm",
};

export function manifest(version, dir, baseUrl, notes) {
  const platforms = {};
  for (const [target, file] of Object.entries(ASSETS)) {
    const sig = join(dir, `${file}.sig`);
    if (!existsSync(join(dir, file)) || !existsSync(sig)) continue;
    platforms[target] = { signature: readFileSync(sig, "utf8").trim(), url: `${baseUrl.replace(/\/$/, "")}/${encodeURIComponent(file)}` };
  }
  if (!Object.keys(platforms).length) throw new Error(`no signed packages in ${dir}`);
  return { version: version.replace(/^v/, ""), notes: notes ?? "", pub_date: new Date().toISOString().replace(/\.\d+Z$/, "Z"), platforms };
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
  } else {
    console.error("usage: notes | manifest | verify | verify-file");
    process.exit(2);
  }
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replace(/\\/g, "/").split("/").pop())) {
  try { main(); } catch (e) { console.error(String(e.message ?? e)); process.exit(1); }
}
