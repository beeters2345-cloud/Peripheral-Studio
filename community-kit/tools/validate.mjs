#!/usr/bin/env node
// Repository-level checks for community packages. Runs with Node 20+ and no dependencies, in the
// community repository's pull-request check, in build-registry.mjs and by contributors:
//
//   node tools/validate.mjs packages/effects/io.github.you.my-effect [more folders…]
//   node tools/validate.mjs --all packages
//
// The app's own checks (device definitions, layouts, the engine's PSFX compiler) are stricter and
// run too: `cargo run -q -p ps-extensions --example validate -- <folder>` in the main repository.
import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { basename, dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
// psfx.mjs sits next to this file in the community repository and one level up in the main one.
const psfxPath = existsSync(join(here, "psfx.mjs")) ? join(here, "psfx.mjs") : join(here, "..", "psfx.mjs");
const { compile, PsfxError } = await import(pathToFileURL(psfxPath).href);

export const LIMITS = { files: 64, fileBytes: 512 * 1024, packageBytes: 4 * 1024 * 1024 };
export const EXTENSIONS = ["json", "psfx", "md", "txt", "png", "jpg", "jpeg", "webp"];
export const INSTALLABLE = ["device-definition", "device-layout", "lighting-effect", "lighting-profile", "desk-profile"];
export const CATEGORIES = { devices: ["device-definition", "device-layout"], layouts: ["device-layout"], effects: ["lighting-effect"], profiles: ["lighting-profile", "desk-profile", "lighting-effect"] };
export const PERMISSIONS = ["key-presses", "audio-capture", "screen-capture", "hid-devices", "network"];
export const OFFICIAL_PREFIX = "io.github.peripheral-studio.";
const ID_RE = /^[a-z0-9-]+(\.[a-z0-9-]+){2,}$/;
const SEMVER_RE = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;
const HEX = /^#[0-9a-fA-F]{6}$/;
const KEY_EFFECTS = ["reactive", "ripple"];

/** Every file of a package folder (hidden files skipped), as { path, data }. */
export function readPackage(dir) {
  const out = [];
  const walk = (d) => {
    for (const name of readdirSync(d).sort()) {
      if (name.startsWith(".")) continue;
      const p = join(d, name);
      if (statSync(p).isDirectory()) walk(p);
      else out.push({ path: relative(dir, p).split(sep).join("/"), data: readFileSync(p) });
      if (out.length > LIMITS.files * 2) throw new Error("too many files");
    }
  };
  walk(dir);
  return out;
}

function looksExecutable(b) {
  const s = (n) => b.subarray(0, n).toString("latin1");
  return s(2) === "MZ" || s(4) === "\x7fELF" || s(2) === "#!" || s(4) === "PK\x03\x04" || s(4) === "\xcf\xfa\xed\xfe" || s(4) === "\xca\xfe\xba\xbe" || s(4) === "\0asm";
}

function defaults(params) {
  const v = {};
  for (const p of params ?? []) v[p.id] = p.default;
  return v;
}

function checkParams(params, e) {
  if (!Array.isArray(params)) { if (params !== undefined) e.push("params must be a list"); return; }
  const ids = new Set();
  for (const p of params) {
    if (!p || typeof p.id !== "string") { e.push("every parameter needs an id"); continue; }
    if (ids.has(p.id)) e.push(`parameter ${p.id} is declared twice`);
    ids.add(p.id);
    if (typeof p.label !== "string" || !p.label.trim() || p.label.length > 40) e.push(`parameter ${p.id}: label must be 1 to 40 characters`);
    switch (p.type) {
      case "number":
        if (![p.min, p.max, p.default].every(Number.isFinite) || p.min > p.max || p.default < p.min || p.default > p.max) e.push(`parameter ${p.id}: needs min ≤ default ≤ max`);
        break;
      case "color": if (!HEX.test(p.default ?? "")) e.push(`parameter ${p.id}: default must be #rrggbb`); break;
      case "palette": if (!Array.isArray(p.default) || !p.default.length || p.default.length > 16 || !p.default.every((c) => HEX.test(c))) e.push(`parameter ${p.id}: default must be 1 to 16 #rrggbb colours`); break;
      case "toggle": if (typeof p.default !== "boolean") e.push(`parameter ${p.id}: default must be true or false`); break;
      case "choice":
        if (!Array.isArray(p.options) || !p.options.length || !p.options.every((o) => Number.isFinite(o.value) && typeof o.label === "string")) e.push(`parameter ${p.id}: options need a numeric value and a label`);
        else if (!p.options.some((o) => o.value === p.default)) e.push(`parameter ${p.id}: default must be one of the option values`);
        break;
      default: e.push(`parameter ${p.id}: type must be number, color, palette, toggle or choice`);
    }
  }
}

/** Compiles a script; returns the permissions it needs, or pushes problems. */
function checkScript(source, params, where, e) {
  try {
    const prog = compile(source, params);
    const needs = new Set();
    if (prog.usesKeys) needs.add("key-presses");
    if (prog.usesAudio) needs.add("audio-capture");
    return needs;
  } catch (err) {
    e.push(`${where}: ${err instanceof PsfxError ? err.message : String(err)}`);
    return new Set();
  }
}

function layerNeeds(layers, where, e) {
  const needs = new Set();
  if (!Array.isArray(layers) || layers.length < 1 || layers.length > 32) { e.push(`${where}: needs 1 to 32 layers`); return needs; }
  for (const l of layers) {
    const ty = l?.effect?.type;
    if (!ty) { e.push(`${where}: every layer needs an effect with a type`); continue; }
    if (l.mask) e.push(`${where}: layer ${l.name ?? l.id} has a mask; masks belong to one device model, remove it`);
    if (ty === "paint") e.push(`${where}: layer ${l.name ?? l.id} paints single LEDs; use a spatial effect instead`);
    if (KEY_EFFECTS.includes(ty) || (ty === "keyframes" && l.effect.trigger === "key_press")) needs.add("key-presses");
    if (ty === "audio") needs.add("audio-capture");
    if (ty === "ambient") needs.add("screen-capture");
    if (ty === "script") {
      if (typeof l.effect.source !== "string") e.push(`${where}: script layer ${l.name ?? l.id} has no source`);
      else for (const n of checkScript(l.effect.source, l.effect.params ?? {}, `${where} › ${l.name ?? l.id}`, e)) needs.add(n);
    }
  }
  return needs;
}

/**
 * Checks one package folder. `category` is the folder it sits in (devices, layouts, effects,
 * profiles), when known. Returns { ok, problems, warnings, manifest, files, effects, profiles }.
 */
export function validatePackage(dir, { category } = {}) {
  const problems = [], warnings = [];
  const res = { ok: false, problems, warnings, manifest: null, files: [], effects: [], profiles: [] };
  let files;
  try { files = readPackage(dir); } catch (err) { problems.push(String(err.message ?? err)); return res; }
  res.files = files;

  // Files.
  if (files.length > LIMITS.files) problems.push(`${files.length} files; a package may have at most ${LIMITS.files}`);
  const total = files.reduce((s, f) => s + f.data.length, 0);
  if (total > LIMITS.packageBytes) problems.push(`the package is ${total} bytes; the limit is ${LIMITS.packageBytes}`);
  const text = {};
  for (const f of files) {
    const ext = f.path.includes(".") ? f.path.split(".").pop().toLowerCase() : "";
    if (!EXTENSIONS.includes(ext)) problems.push(`${f.path}: .${ext} files are not allowed (allowed: ${EXTENSIONS.join(", ")})`);
    if (f.data.length > LIMITS.fileBytes) problems.push(`${f.path}: ${f.data.length} bytes; files may be at most ${LIMITS.fileBytes}`);
    if (looksExecutable(f.data)) problems.push(`${f.path}: looks like a program or an archive; packages hold data only`);
    if (["json", "psfx", "md", "txt"].includes(ext)) {
      const s = f.data.toString("utf8");
      if (Buffer.from(s, "utf8").compare(f.data) !== 0) problems.push(`${f.path}: not valid UTF-8 text`);
      text[f.path] = s.replace(/^\uFEFF/, "");
    }
  }

  // Manifest.
  if (!("extension.json" in text)) { problems.push("extension.json is missing"); return res; }
  let m;
  try { m = JSON.parse(text["extension.json"]); } catch (err) { problems.push(`extension.json: ${err.message}`); return res; }
  res.manifest = m;
  const need = ["apiVersion", "id", "name", "version", "author", "description", "license", "minAppVersion", "contents"];
  for (const k of need) if (m[k] === undefined) problems.push(`extension.json: ${k} is required`);
  if (m.apiVersion !== 1) problems.push("extension.json: apiVersion must be 1");
  if (typeof m.id !== "string" || !ID_RE.test(m.id) || m.id.length > 100) problems.push("extension.json: id must look like io.github.yourname.package-name (lowercase letters, digits, - and dots)");
  if (typeof m.version !== "string" || !SEMVER_RE.test(m.version)) problems.push("extension.json: version must be semantic, e.g. 1.0.0");
  if (typeof m.minAppVersion !== "string" || !SEMVER_RE.test(m.minAppVersion)) problems.push("extension.json: minAppVersion must be a version, e.g. 0.4.0");
  if (typeof m.name !== "string" || !m.name.trim() || m.name.length > 80) problems.push("extension.json: name must be 1 to 80 characters");
  if (typeof m.description !== "string" || !m.description.trim() || m.description.length > 500) problems.push("extension.json: description must be 1 to 500 characters");
  if (!m.author?.name) problems.push("extension.json: author.name is required");
  if (Array.isArray(m.tags) && m.tags.length > 10) problems.push("extension.json: at most 10 tags");
  for (const p of m.previews ?? []) if (!text[p] && !files.some((f) => f.path === p)) problems.push(`extension.json: preview ${p} is not in the package`);
  for (const p of m.permissions ?? []) if (!PERMISSIONS.includes(p)) problems.push(`extension.json: unknown permission ${p}`);
  for (const d of m.devices ?? []) if (!/^[0-9a-fA-F]{4}$/.test(d.vid ?? "") || !/^[0-9a-fA-F]{4}$/.test(d.pid ?? "")) problems.push("extension.json: devices need 4-digit hexadecimal vid and pid");
  if (m.dependencies && m.id in m.dependencies) problems.push("extension.json: a package cannot depend on itself");
  if (dir && m.id && basename(resolve(dir)) !== m.id) problems.push(`the folder must be named after the id (${m.id})`);
  if (!files.some((f) => f.path === "README.md")) warnings.push("add a README.md: what it does, how it was tested, known issues");
  if (!m.testing) warnings.push("extension.json: describe how it was tested in testing");

  // Contents.
  const declared = new Set(m.permissions ?? []);
  const needs = new Set();
  const kinds = new Set();
  for (const c of Array.isArray(m.contents) ? m.contents : []) {
    kinds.add(c.kind);
    if (!INSTALLABLE.includes(c.kind)) { problems.push(`${c.path}: ${c.kind} content cannot be installed (allowed: ${INSTALLABLE.join(", ")})`); continue; }
    if (typeof c.path !== "string" || c.path.includes("..") || c.path.startsWith("/") || c.path.includes("\\")) { problems.push(`${c.path}: paths must be relative, with /`); continue; }
    const body = text[c.path];
    if (body === undefined) { problems.push(`${c.path}: file missing`); continue; }
    let j;
    try { j = JSON.parse(body); } catch (err) { problems.push(`${c.path}: ${err.message}`); continue; }
    const e = [];
    if (c.kind === "lighting-effect") {
      if (j.format !== "psfx/1") e.push("format must be psfx/1");
      if (!j.name) e.push("name is required");
      checkParams(j.params, e);
      const src = j.script ? text[j.script] : j.source;
      if (j.script && j.source) e.push("give either script or source, not both");
      if (typeof src !== "string") e.push(j.script ? `script ${j.script} is missing` : "give script (a .psfx file) or source");
      else for (const n of checkScript(src, defaults(j.params), "script", e)) needs.add(n);
      if (!e.length) res.effects.push({ path: c.path, name: j.name, description: j.description ?? "", source: src, params: j.params ?? [] });
    } else if (c.kind === "lighting-profile") {
      if (j.format !== 1) e.push("format must be 1");
      if (!j.name) e.push("name is required");
      for (const n of layerNeeds(j.scene?.layers, "scene", e)) needs.add(n);
      if (!e.length) res.profiles.push({ path: c.path, kind: "lighting", name: j.name, description: j.description ?? "", data: j });
    } else if (c.kind === "desk-profile") {
      if (j.format !== 1) e.push("format must be 1");
      if (!j.name) e.push("name is required");
      if (!(j.width >= 10 && j.width <= 1000 && j.height >= 10 && j.height <= 1000)) e.push("width and height must be 10 to 1000");
      if (!Array.isArray(j.slots) || !j.slots.length || j.slots.length > 12) e.push("needs 1 to 12 slots");
      else for (const s of j.slots) if (!["keyboard", "mouse", "mousepad", "laptop", "other"].includes(s.kind)) e.push(`slot kind ${s.kind} is not keyboard, mouse, mousepad, laptop or other`);
      for (const n of layerNeeds(j.layers, "layers", e)) needs.add(n);
      if (!e.length) res.profiles.push({ path: c.path, kind: "desk", name: j.name, description: j.description ?? "", data: j });
    } else if (c.kind === "device-definition") {
      for (const k of ["id", "vendor", "model", "kind", "usb", "protocol", "status", "sources"]) if (j[k] === undefined) e.push(`${k} is required`);
      if (j.status === "verified") e.push("community definitions cannot claim verified support; maintainers verify after a physical test");
      if (j.protocol?.family === "adapter") e.push("a community definition cannot use a dedicated adapter (that is code)");
      for (const [k, f] of Object.entries(j.features ?? {})) if (f?.status === "verified") e.push(`feature ${k} cannot be marked verified`);
      for (const u of j.usb ?? []) {
        const listed = (m.devices ?? []).some((d) => d.vid?.toLowerCase() === u.vid?.toLowerCase() && d.pid?.toLowerCase() === u.pid?.toLowerCase());
        if (!listed) e.push(`USB id ${u.vid}:${u.pid} must also be listed in the manifest's devices`);
      }
    } else if (c.kind === "device-layout") {
      if (j.format !== 1) e.push("format must be 1");
      if (typeof j.device !== "string") e.push("device (the device id it draws) is required");
      if (!j.keyboards && !j.zones && !j.art) e.push("a layout needs keyboards, or art and zones");
    }
    problems.push(...e.map((x) => `${c.path}: ${x}`));
  }
  for (const n of needs) if (!declared.has(n)) problems.push(`the content reads ${n} but the manifest does not declare it in permissions`);
  for (const p of declared) if (!needs.has(p) && ["key-presses", "audio-capture", "screen-capture"].includes(p)) warnings.push(`permission ${p} is declared but nothing uses it; remove it`);
  for (const p of declared) if (["hid-devices", "network"].includes(p)) problems.push(`permission ${p} is reserved and cannot be granted to community packages yet`);
  if (category && CATEGORIES[category]) {
    for (const k of kinds) if (!CATEGORIES[category].includes(k)) problems.push(`${k} content belongs in another folder than packages/${category}`);
  }
  res.ok = problems.length === 0;
  return res;
}

/** Package folders under a packages/ directory: packages/<category>/<id>. */
export function packageFolders(root) {
  const out = [];
  for (const cat of readdirSync(root).sort()) {
    const cd = join(root, cat);
    if (!statSync(cd).isDirectory()) continue;
    for (const id of readdirSync(cd).sort()) {
      const pd = join(cd, id);
      if (statSync(pd).isDirectory() && !id.startsWith(".")) out.push({ category: cat, dir: pd });
    }
  }
  return out;
}

function categoryOf(dir) {
  const parent = basename(dirname(resolve(dir)));
  return parent in CATEGORIES ? parent : undefined;
}

// Command line.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const all = args[0] === "--all";
  const targets = all ? packageFolders(args[1] ?? "packages") : args.map((d) => ({ dir: d, category: categoryOf(d) }));
  if (!targets.length) { console.error("usage: node tools/validate.mjs <package folder>… | --all [packages]"); process.exit(2); }
  let failed = 0;
  const report = [];
  for (const t of targets) {
    const r = validatePackage(t.dir, { category: t.category });
    report.push({ package: t.dir, id: r.manifest?.id, version: r.manifest?.version, ok: r.ok, problems: r.problems, warnings: r.warnings });
    console.log(`${r.ok ? "ok  " : "FAIL"} ${t.dir}${r.manifest ? ` (${r.manifest.id} ${r.manifest.version})` : ""}`);
    for (const p of r.problems) console.log(`     ✗ ${p}`);
    for (const w of r.warnings) console.log(`     ! ${w}`);
    if (!r.ok) failed++;
  }
  if (process.env.GITHUB_STEP_SUMMARY) {
    const { appendFileSync } = await import("node:fs");
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, `## Package check\n\n` + report.map((r) => `- ${r.ok ? "✅" : "❌"} \`${r.package}\`${r.problems.map((p) => `\n  - ✗ ${p}`).join("")}${r.warnings.map((w) => `\n  - ⚠ ${w}`).join("")}`).join("\n") + "\n");
  }
  process.exit(failed ? 1 : 0);
}
