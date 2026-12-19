#!/usr/bin/env node
// Copies the community kit (the source of truth, in the main repository) to where it is used:
//
//   node community-kit/tools/sync.mjs --community <checkout of Peripheral-Studio-Community>
//   node community-kit/tools/sync.mjs --site site
//
// Community repository: schemas/, docs/, prompts/, features.json, tools/ (validator, registry
// builder, PSFX, prompt generator). Example packages are added when missing and never replace a
// package folder that already exists there. Website: site/kit/ (PSFX, prompt generator,
// features.json, prompts) for its effect previews and prompt generator.
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, copyFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const kit = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const opt = (k) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : null; };
const replaceDir = (from, to) => { rmSync(to, { recursive: true, force: true }); cpSync(from, to, { recursive: true }); };
const copy = (from, to) => { mkdirSync(dirname(to), { recursive: true }); copyFileSync(from, to); };

const community = opt("--community");
if (community) {
  if (!existsSync(join(community, ".git"))) { console.error(`${community} is not a git checkout`); process.exit(2); }
  for (const d of ["schemas", "docs", "prompts"]) replaceDir(join(kit, d), join(community, d));
  copy(join(kit, "features.json"), join(community, "features.json"));
  for (const f of ["validate.mjs", "build-registry.mjs"]) copy(join(kit, "tools", f), join(community, "tools", f));
  for (const f of ["psfx.mjs", "prompt-generator.mjs"]) copy(join(kit, f), join(community, "tools", f));
  let added = 0;
  const ex = join(kit, "examples", "packages");
  for (const cat of readdirSync(ex)) for (const id of readdirSync(join(ex, cat))) {
    const to = join(community, "packages", cat, id);
    if (!existsSync(to)) { cpSync(join(ex, cat, id), to, { recursive: true }); added++; }
  }
  console.log(`community repository updated (${added} example package(s) added)`);
}

const site = opt("--site");
if (site) {
  const to = join(site, "kit");
  rmSync(to, { recursive: true, force: true });
  for (const f of ["psfx.mjs", "prompt-generator.mjs", "features.json"]) copy(join(kit, f), join(to, f));
  cpSync(join(kit, "prompts"), join(to, "prompts"), { recursive: true });
  console.log(`website kit updated in ${to}`);
}

if (!community && !site) { console.error("usage: sync.mjs --community <checkout> | --site <site folder>"); process.exit(2); }
