// Beta releases: the next version number, the release commit's files, and the release notes.
//
//   node tools/release/beta.mjs next [beta|alpha]    → e.g. 0.3.0-beta.2 or 0.4.0-alpha.1 (from Cargo.toml and git tags)
//   node tools/release/beta.mjs stamp <version>      → writes the version into Cargo.toml, app/package.json
//                                                      and CHANGELOG.md (a "## [<version>]" section built
//                                                      from the notes), for the tagged release commit only
//   node tools/release/beta.mjs notes <version> [prev-tag] → release notes (markdown) to stdout
//
// Version rule: betas lead up to the next minor release. With 0.2.1 released, betas are
// 0.3.0-beta.1, 0.3.0-beta.2, … until 0.3.0 itself is released; a prerelease version already in
// Cargo.toml (say 0.4.0-dev) sets the target directly.
//
// Notes come from what changed since the previous release tag: the commits (sorted into sections
// by what they touch and say), the CHANGELOG's Unreleased section, and the hardware checklist
// (docs/development-checklist.md) for verification status, blockers and known limitations.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();

function cargoVersion() {
  const m = /\[workspace\.package\][^\[]*?\nversion\s*=\s*"([^"]+)"/s.exec(readFileSync("Cargo.toml", "utf8"));
  if (!m) throw new Error("no [workspace.package] version in Cargo.toml");
  return m[1];
}

const parse = (v) => {
  const m = /^(\d+)\.(\d+)\.(\d+)(?:-(.+))?$/.exec(v);
  if (!m) throw new Error(`not semver: ${v}`);
  return { major: +m[1], minor: +m[2], patch: +m[3], pre: m[4] ?? null };
};

function tags() {
  return git("tag", "--list", "v*").split("\n").filter(Boolean);
}

const numbered = (existing, base, channel) =>
  existing
    .map((t) => new RegExp(`^v${base.replace(/\./g, "\\.")}-${channel}\\.(\\d+)$`).exec(t))
    .filter(Boolean)
    .map((m) => +m[1]);

/** The version betas currently lead up to: the next minor after the last stable release. */
function betaBase(version, existing) {
  const v = parse(version);
  if (v.pre) return `${v.major}.${v.minor}.${v.patch}`;
  if (existing.includes(`v${version}`)) return `${v.major}.${v.minor + 1}.0`;
  return version;
}

export function nextBeta(version, existing) {
  const base = betaBase(version, existing);
  const n = numbered(existing, base, "beta");
  return `${base}-beta.${n.length ? Math.max(...n) + 1 : 1}`;
}

/**
 * Alphas are always newer than every published beta, so alpha users are offered each new alpha
 * (semantic versions order X.Y.Z-alpha before X.Y.Z-beta). While betas of X.Y.0 are out, alphas
 * are X.(Y+1).0-alpha.N; before the first beta of a version, alphas share its number.
 */
export function nextAlpha(version, existing) {
  let base = betaBase(version, existing);
  if (numbered(existing, base, "beta").length) {
    const b = parse(base);
    base = `${b.major}.${b.minor + 1}.0`;
  }
  const n = numbered(existing, base, "alpha");
  return `${base}-alpha.${n.length ? Math.max(...n) + 1 : 1}`;
}

/** The release tag before this one (any version tag older than `version`, by semver). */
export function previousTag(version, existing) {
  const newer = (a, b) => {
    const x = parse(a), y = parse(b);
    for (const k of ["major", "minor", "patch"]) if (x[k] !== y[k]) return x[k] > y[k];
    if (x.pre === y.pre) return false;
    if (x.pre === null) return true;
    if (y.pre === null) return false;
    const xs = x.pre.split("."), ys = y.pre.split(".");
    for (let i = 0; i < Math.max(xs.length, ys.length); i++) {
      if (xs[i] === undefined) return false;
      if (ys[i] === undefined) return true;
      const xn = /^\d+$/.test(xs[i]), yn = /^\d+$/.test(ys[i]);
      if (xn && yn && +xs[i] !== +ys[i]) return +xs[i] > +ys[i];
      if (xs[i] !== ys[i]) return xs[i] > ys[i];
    }
    return false;
  };
  const older = existing.filter((t) => /^v\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$/.test(t) && newer(version, t.slice(1)));
  older.sort((a, b) => (newer(a.slice(1), b.slice(1)) ? -1 : 1));
  return older[0] ?? null;
}

// ---- notes -------------------------------------------------------------------------------------

const SECTIONS = [
  ["hardware", "Newly supported hardware"],
  ["features", "New features"],
  ["fixes", "Bug fixes"],
  ["performance", "Performance improvements"],
  ["ui", "UI improvements"],
  ["other", "Other changes"],
];

/** Sorts one commit into a section by its subject and the files it touched. */
export function classify(subject, files) {
  const s = subject.toLowerCase();
  const only = (re) => files.length > 0 && files.every((f) => re.test(f));
  if (/^(release|merge)\b/.test(s)) return null;
  if (only(/^(docs\/|research\/|night-report\/|README|CHANGELOG|CLAUDE\.md|THIRD_PARTY|\.github\/|tools\/release\/)/)) return "other";
  if (/\b(fix|fixes|fixed|bug|crash|regression|wrong|broken|disappear)/.test(s)) return "fixes";
  if (/\b(faster|performance|optimi[sz]|latency|cpu|memory|speed)/.test(s)) return "performance";
  if (/\b(support|driver|devices?|lighting for|keyboards?|mice|mouse|mousepads?|razer|aula|bloody|epomaker|asus|wooting|f75|naga)\b/.test(s) && files.some((f) => /^crates\/(adapters|ps-devices|ps-discovery)\//.test(f))) return "hardware";
  if (only(/^app\/src\/(?!dev\/)/) || /\b(ui|page|screen|layout|design|button|badge|dialog)\b/.test(s)) return "ui";
  if (/^(add|show|let|allow|new|support|build|implement)\b/.test(s)) return "features";
  return "other";
}

function commitsSince(prev) {
  const range = prev ? `${prev}..HEAD` : "HEAD";
  const raw = git("log", "--no-merges", "--format=%x1e%h%x1f%s%x1f%b", "--name-only", range, ...(prev ? [] : ["-n", "60"]));
  return raw
    .split("\x1e")
    .filter((c) => c.trim())
    .map((c) => {
      const [hash, subject, rest = ""] = c.split("\x1f");
      // %b may run into the file list: files are the lines after the last blank line.
      const parts = rest.trim().split(/\n\s*\n/);
      const files = (parts.length > 1 ? parts[parts.length - 1] : rest).split("\n").map((f) => f.trim()).filter((f) => f && !/\s/.test(f) && f.includes("/") || /^[\w.-]+\.\w+$/.test(f));
      return { hash, subject: subject.trim(), files };
    });
}

function unreleased() {
  if (!existsSync("CHANGELOG.md")) return "";
  const m = /^## \[Unreleased\]\s*\n([\s\S]*?)(?=^## \[)/m.exec(readFileSync("CHANGELOG.md", "utf8"));
  return m ? m[1].trim() : "";
}

function checklist() {
  if (!existsSync("docs/development-checklist.md")) return { verified: [], unverified: [], blocked: [] };
  const t = readFileSync("docs/development-checklist.md", "utf8");
  const rows = [...t.matchAll(/^\|\s*([^|]+?)\s*\|\s*([^|]+?)\s*\|\s*([^|]+?)\s*\|\s*([^|]+?)\s*\|$/gm)]
    .map((m) => m.slice(1).map((x) => x.trim()))
    .filter((r) => r[0] !== "Family" && !/^-+$/.test(r[0]));
  const blockedSection = /^## Blocked\s*\n([\s\S]*?)(?=^## |\Z)/m.exec(t);
  return {
    verified: rows.filter((r) => /^yes/i.test(r[3])).map((r) => `${r[1]} (${r[0]})`),
    unverified: rows.filter((r) => !/^yes/i.test(r[3])).map((r) => `${r[1]} (${r[0]}): ${r[2]}`),
    blocked: blockedSection ? blockedSection[1].split("\n").filter((l) => l.startsWith("- ")).map((l) => l.slice(2)) : [],
  };
}

export function notes(version, prev) {
  const commits = commitsSince(prev);
  const by = Object.fromEntries(SECTIONS.map(([k]) => [k, []]));
  for (const c of commits) {
    const k = classify(c.subject, c.files);
    if (k) by[k].push(c);
  }
  const hw = checklist();
  const out = [];
  if (/-alpha/.test(version)) {
    out.push(`**Alpha ${version}** — an experimental build: new features and hardware drivers that may be unfinished or unstable. ${prev ? `Changes since ${prev}.` : ""} Installed copies on the Latest Release channel update to it automatically; Stable users are not offered it.`);
  } else {
    out.push(`**Beta ${version}** — a preview for testing. ${prev ? `Changes since ${prev}.` : "First beta."} Installed copies on the Latest Release channel update to it automatically; Stable users are not offered it.`);
  }
  out.push("");
  for (const [k, title] of SECTIONS) {
    if (!by[k].length) continue;
    out.push(`### ${title}`);
    for (const c of by[k]) out.push(`- ${c.subject} (${c.hash})`);
    out.push("");
  }
  const u = unreleased();
  if (u) {
    out.push("### Details (CHANGELOG, unreleased)");
    out.push(u.replace(/^### /gm, "#### "));
    out.push("");
  }
  out.push("### Hardware verification status");
  if (hw.verified.length) out.push(`- Tested on the physical device: ${hw.verified.join("; ")}.`);
  for (const r of hw.unverified) out.push(`- Not yet tested on the device: ${r}.`);
  out.push("");
  out.push("### Known issues and remaining limitations");
  out.push(`- ${/-alpha/.test(version) ? "Alpha builds are experimental" : "Beta builds are previews"}: report problems with Settings › Diagnostics › Copy report.`);
  for (const b of hw.blocked) out.push(`- ${b}`);
  out.push("");
  return out.join("\n");
}

function stamp(version) {
  const prev = previousTag(version, tags());
  const body = notes(version, prev);
  const old = cargoVersion();
  let cargo = readFileSync("Cargo.toml", "utf8");
  // Cargo.lock records the workspace crates' versions too (local packages have no "source").
  if (existsSync("Cargo.lock")) {
    const esc = old.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    // name, version, then source for registry packages: a local package has no source line.
    const re = new RegExp(`(\\[\\[package\\]\\]\\r?\\nname = "[^"]+"\\r?\\nversion = )"${esc}"(?=\\r?\\n(?!source = ))`, "g");
    const lock = readFileSync("Cargo.lock", "utf8").replace(re, `$1"${version}"`);
    writeFileSync("Cargo.lock", lock);
  }
  cargo = cargo.replace(/(\[workspace\.package\][^\[]*?\nversion\s*=\s*")([^"]+)(")/s, `$1${version}$3`);
  writeFileSync("Cargo.toml", cargo);
  const pkg = JSON.parse(readFileSync("app/package.json", "utf8"));
  pkg.version = version;
  writeFileSync("app/package.json", JSON.stringify(pkg, null, 2) + "\n");
  const date = new Date().toISOString().slice(0, 10);
  let log = readFileSync("CHANGELOG.md", "utf8");
  // The release section goes right after "## [Unreleased]" (which keeps collecting until stable).
  const section = `## [${version}] - ${date}\n\n${body.replace(/^### /gm, "### ").trim()}\n\n`;
  const at = log.search(/^## \[(?!Unreleased)/m);
  log = at < 0 ? `${log.trimEnd()}\n\n${section}` : log.slice(0, at) + section + log.slice(at);
  writeFileSync("CHANGELOG.md", log);
  writeFileSync("beta-notes.md", body);
  console.log(`stamped ${version} (previous release ${prev ?? "none"})`);
}

function main() {
  const [cmd, ...a] = process.argv.slice(2);
  if (cmd === "next") console.log((a[0] === "alpha" ? nextAlpha : nextBeta)(cargoVersion(), tags()));
  else if (cmd === "stamp") stamp(a[0]);
  else if (cmd === "notes") process.stdout.write(notes(a[0], a[1] ?? previousTag(a[0], tags())));
  else if (cmd === "previous") console.log(previousTag(a[0], tags()) ?? "");
  else {
    console.error("usage: next [beta|alpha] | stamp <version> | notes <version> [prev] | previous <version>");
    process.exit(2);
  }
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replace(/\\/g, "/").split("/").pop())) {
  try { main(); } catch (e) { console.error(String(e.message ?? e)); process.exit(1); }
}
