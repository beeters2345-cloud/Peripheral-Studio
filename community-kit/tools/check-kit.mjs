#!/usr/bin/env node
// Consistency check for the community kit, run in CI. It fails when:
//  - a feature in features.json lacks its schema, docs, prompt or folder;
//  - a prompt or doc refers to a file in this repository that does not exist;
//  - PSFX inputs or functions differ between the Rust engine, the JavaScript previews and the docs;
//  - content kinds or permissions differ between the Rust package manager and features.json;
//  - a schema or JSON file does not parse; a prompt template is malformed.
// When a feature becomes community-extensible, this check is what forces the kit to follow.
import { readFileSync, existsSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { FUNCTION_NAMES, INPUTS } from "../psfx.mjs";
import { fieldsOf, generatePrompt } from "../prompt-generator.mjs";

const kit = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repo = resolve(kit, "..");
const problems = [];
const fail = (m) => problems.push(m);
const text = (p) => readFileSync(join(repo, p), "utf8");
const exists = (p) => existsSync(join(repo, p));

const features = JSON.parse(text("community-kit/features.json"));

// 1. Features have everything they need.
for (const c of features.categories) {
  for (const key of ["docs", "prompt"]) if (!c[key] || !exists(c[key])) fail(`feature ${c.id}: ${key} ${c[key]} is missing`);
  if (c.status === "available") {
    if (!c.schema || !exists(c.schema)) fail(`feature ${c.id}: schema ${c.schema} is missing`);
    if (!c.example) fail(`feature ${c.id}: no example package named`);
    else if (!exists(`community-kit/examples/${c.folder}/${c.example}/extension.json`)) fail(`feature ${c.id}: example community-kit/examples/${c.folder}/${c.example} is missing`);
  }
}
for (const p of features.prompts) { if (!exists(p.file)) fail(`prompt ${p.id}: ${p.file} is missing`); if (!p.summary) fail(`prompt ${p.id}: no summary in features.json`); }
const promptFiles = readdirSync(join(kit, "prompts")).filter((f) => f.endsWith(".md") && !f.startsWith("_"));
for (const f of promptFiles) if (!features.prompts.some((p) => p.file === `community-kit/prompts/${f}`)) fail(`prompt ${f} is not listed in features.json`);

// 2. Schemas and JSON parse.
for (const f of readdirSync(join(kit, "schemas"))) {
  try { JSON.parse(readFileSync(join(kit, "schemas", f), "utf8")); } catch (e) { fail(`schema ${f}: ${e.message}`); }
}

// 3. Paths mentioned in prompts and docs exist (main-repository paths only).
const ROOTS = ["crates/", "app/", "docs/", "research/", "community-kit/", "tools/"];
const FILES = ["CLAUDE.md", "CONTRIBUTING.md", "CHANGELOG.md", "THIRD_PARTY_NOTICES.md", "AGENTS.md"];
const docs = [...promptFiles.map((f) => `community-kit/prompts/${f}`), "community-kit/prompts/_rules.md", "community-kit/prompts/_submit.md",
  ...readdirSync(join(kit, "docs")).map((f) => `community-kit/docs/${f}`), "community-kit/README.md"];
for (const d of docs) {
  if (!exists(d)) { fail(`${d} is missing`); continue; }
  for (const m of text(d).matchAll(/`([^`\s]+)`/g)) {
    let p = m[1].replace(/[),.:;]+$/, "");
    if (!(ROOTS.some((r) => p.startsWith(r)) || FILES.includes(p))) continue;
    if (/[<>*{}]/.test(p)) continue; // placeholders and globs
    p = p.replace(/#.*$/, "");
    // Community-repository paths: its docs/, schemas/ and tools/ are copies of community-kit/.
    const kitCopy = ["docs/", "schemas/", "tools/"].some((r) => p.startsWith(r)) ? `community-kit/${p}` : null;
    if (!exists(p) && !(kitCopy && exists(kitCopy))) fail(`${d} mentions ${p}, which does not exist`);
  }
}

// 4. PSFX: engine, previews and docs agree.
const rust = text("crates/ps-fx/src/lib.rs");
const rustFns = [...rust.slice(rust.indexOf("const FUNCS")).split("];")[0].matchAll(/\("(\w+)", Func::/g)].map((m) => m[1]);
const rustInputs = JSON.parse("[" + /pub const INPUTS: &\[&str\] = &\[([^\]]+)\]/.exec(rust)[1] + "]");
const same = (a, b) => a.length === b.length && a.every((x) => b.includes(x));
if (!same(rustFns, FUNCTION_NAMES)) fail(`PSFX functions differ: Rust [${rustFns}] vs JavaScript [${FUNCTION_NAMES}]`);
if (!same(rustInputs, INPUTS)) fail(`PSFX inputs differ: Rust [${rustInputs}] vs JavaScript [${INPUTS}]`);
const effectsDoc = text("community-kit/docs/effects.md");
for (const f of FUNCTION_NAMES) if (!effectsDoc.includes(`\`${f}(`)) fail(`docs/effects.md does not document ${f}()`);
for (const i of INPUTS) if (!new RegExp("`" + i + "`").test(effectsDoc)) fail(`docs/effects.md does not document the input ${i}`);
if (!rust.includes(`pub const FORMAT: &str = "${features.psfx}"`)) fail(`PSFX format in features.json (${features.psfx}) differs from crates/ps-fx`);

// 5. Content kinds and permissions agree with the Rust package manager.
const ext = text("crates/ps-extensions/src/lib.rs");
const kebab = (s) => s.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
const enumBody = (name) => ext.slice(ext.indexOf(`pub enum ${name}`)).split("\n}")[0];
const rustKinds = [...enumBody("ContentKind").matchAll(/^\s{4}([A-Z]\w+),/gm)].map((m) => kebab(m[1]));
const rustPerms = [...enumBody("Permission").matchAll(/^\s{4}([A-Z]\w+),/gm)].map((m) => kebab(m[1]));
for (const c of features.categories) for (const k of c.kinds) if (!rustKinds.includes(k)) fail(`feature ${c.id}: kind ${k} is not a ContentKind in crates/ps-extensions`);
if (!same(rustPerms, features.permissions.map((p) => p.id))) fail(`permissions differ: Rust [${rustPerms}] vs features.json [${features.permissions.map((p) => p.id)}]`);
const manifestSchema = JSON.parse(text("community-kit/schemas/manifest.schema.json"));
if (!same(manifestSchema.properties.permissions.items.enum, rustPerms)) fail("manifest.schema.json permissions differ from the Rust Permission enum");
if (!same(manifestSchema.properties.contents.items.properties.kind.enum, rustKinds)) fail("manifest.schema.json content kinds differ from the Rust ContentKind enum");
const content = text("crates/ps-extensions/src/content.rs");
for (const c of features.categories.filter((c) => c.status === "available")) {
  for (const k of c.kinds) {
    const variant = k.split("-").map((w) => w[0].toUpperCase() + w.slice(1)).join("");
    if (!content.slice(content.indexOf("pub fn supported")).split("\n}")[0].includes(`ContentKind::${variant}`)) fail(`feature ${c.id}: kind ${k} is listed as available but content::supported does not install it`);
  }
}

// 6. Prompt templates fill without leftovers.
const includes = Object.fromEntries(readdirSync(join(kit, "prompts")).filter((f) => f.startsWith("_")).map((f) => [f, readFileSync(join(kit, "prompts", f), "utf8")]));
for (const f of promptFiles) {
  const t = readFileSync(join(kit, "prompts", f), "utf8");
  if (fieldsOf(t).length === 0) fail(`prompt ${f} declares no fields`);
  try { if (/\{\{/.test(generatePrompt(t, {}, includes))) fail(`prompt ${f} leaves placeholders`); } catch (e) { fail(`prompt ${f}: ${e.message}`); }
}

// 7. Example packages pass the repository checks.
const { validatePackage, packageFolders } = await import("./validate.mjs");
for (const { category, dir } of packageFolders(join(kit, "examples", "packages"))) {
  const r = validatePackage(dir, { category });
  for (const p of r.problems) fail(`example ${dir}: ${p}`);
}

if (problems.length) {
  console.error(`community kit check: ${problems.length} problem(s)\n` + problems.map((p) => ` - ${p}`).join("\n"));
  process.exit(1);
}
console.log(`community kit check: ok (${features.categories.length} categories, ${promptFiles.length} prompts, ${FUNCTION_NAMES.length} PSFX functions)`);
