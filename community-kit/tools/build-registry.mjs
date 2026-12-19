#!/usr/bin/env node
// Builds the community registry index from the packages in a checkout of the community
// repository. Run by its publish workflow after every merge:
//
//   node tools/build-registry.mjs --packages packages --status registry/status.json \
//     --repo owner/name --commit <sha> --previous <url of the deployed index> --out _site
//
// Writes <out>/registry/v1/index.json. Every file is referenced by a raw.githubusercontent.com
// URL pinned to the reviewed commit, with its SHA-256 and size, so the app can verify each
// download. Earlier versions stay in the index (users can roll back); republishing a version
// with different files is refused.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { validatePackage, packageFolders, OFFICIAL_PREFIX } from "./validate.mjs";

export const REGISTRY_FORMAT = "peripheral-studio-registry/1";
export const LEVELS = ["official", "community-verified", "community", "experimental", "unverified", "revoked"];
const sha256 = (b) => createHash("sha256").update(b).digest("hex");

function cmpSemver(a, b) {
  const pa = a.split("-"), pb = b.split("-");
  const na = pa[0].split(".").map(Number), nb = pb[0].split(".").map(Number);
  for (let i = 0; i < 3; i++) if (na[i] !== nb[i]) return na[i] - nb[i];
  if (pa[1] && !pb[1]) return -1;
  if (!pa[1] && pb[1]) return 1;
  return (pa[1] ?? "").localeCompare(pb[1] ?? "", undefined, { numeric: true });
}
export { cmpSemver };

/** The verification level the registry gives a package (packages cannot set their own). */
export function levelFor(id, status) {
  if (status.revoked?.[id]) return "revoked";
  const s = status.packages?.[id]?.verification;
  if (s && LEVELS.includes(s)) return s;
  if (id.startsWith(OFFICIAL_PREFIX)) return "official";
  return "experimental";
}

/** Builds the index. `previous` is the deployed index (or null). Throws on any problem. */
export function buildIndex({ packagesDir, status, repo, commit, previous, now = new Date().toISOString() }) {
  const problems = [];
  const byId = new Map();
  for (const p of previous?.packages ?? []) byId.set(p.id, { ...p, versions: [...p.versions] });
  const seen = new Set();
  for (const { category, dir } of packageFolders(packagesDir)) {
    const r = validatePackage(dir, { category });
    if (!r.ok) { problems.push(...r.problems.map((x) => `${dir}: ${x}`)); continue; }
    const m = r.manifest;
    if (seen.has(m.id)) { problems.push(`${dir}: id ${m.id} is used by two folders`); continue; }
    seen.add(m.id);
    const rel = `packages/${category}/${m.id}`;
    const files = r.files.map((f) => ({ path: f.path, sha256: sha256(f.data), size: f.data.length, url: `https://raw.githubusercontent.com/${repo}/${commit}/${rel}/${f.path}` }));
    const entry = byId.get(m.id) ?? { id: m.id, category, versions: [] };
    entry.category = category;
    const old = entry.versions.find((v) => v.version === m.version);
    if (old) {
      const same = old.files.length === files.length && old.files.every((f) => files.some((g) => g.path === f.path && g.sha256 === f.sha256));
      if (!same) { problems.push(`${dir}: version ${m.version} is already published with different files; raise the version`); continue; }
      continue; // unchanged: keep the published entry (and its pinned commit)
    }
    entry.versions.push({
      version: m.version,
      published: now,
      commit,
      manifest: m,
      files,
      effects: r.effects,
      profiles: r.profiles.map((p) => ({ path: p.path, kind: p.kind, name: p.name, description: p.description, data: p.data })),
    });
    byId.set(m.id, entry);
  }
  if (problems.length) throw Object.assign(new Error(`registry not built:\n${problems.map((p) => ` - ${p}`).join("\n")}`), { problems });

  const packages = [];
  for (const e of byId.values()) {
    e.versions.sort((a, b) => cmpSemver(a.version, b.version));
    const latest = e.versions.at(-1);
    const level = levelFor(e.id, status);
    packages.push({
      id: e.id,
      category: e.category,
      name: latest.manifest.name,
      description: latest.manifest.description,
      author: latest.manifest.author,
      tags: latest.manifest.tags ?? [],
      latest: latest.version,
      verification: level,
      note: status.packages?.[e.id]?.note,
      revoked: status.revoked?.[e.id],
      // Present in the repository now (a removed folder stays listed for installed copies, marked).
      listed: seen.has(e.id),
      updated: latest.published,
      created: e.versions[0].published,
      versions: e.versions,
    });
  }
  packages.sort((a, b) => a.id.localeCompare(b.id));
  return { format: REGISTRY_FORMAT, generated: now, repository: repo, commit, packages };
}

async function fetchPrevious(url) {
  if (!url) return null;
  if (existsSync(url)) return JSON.parse(readFileSync(url, "utf8"));
  const r = await fetch(url, { headers: { "cache-control": "no-cache" } });
  if (r.status === 404) return null; // first publish
  if (!r.ok) throw new Error(`could not read the deployed index (${r.status}); refusing to publish without its history`);
  const j = await r.json();
  if (j.format !== REGISTRY_FORMAT) throw new Error(`the deployed index has format ${j.format}`);
  return j;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const a = Object.fromEntries(process.argv.slice(2).reduce((acc, v, i, all) => (v.startsWith("--") ? [...acc, [v.slice(2), all[i + 1]]] : acc), []));
  for (const k of ["packages", "repo", "commit", "out"]) if (!a[k]) { console.error(`missing --${k}`); process.exit(2); }
  if (!/^[0-9a-f]{40}$/.test(a.commit)) { console.error("--commit must be a full commit SHA"); process.exit(2); }
  const status = a.status && existsSync(a.status) ? JSON.parse(readFileSync(a.status, "utf8")) : {};
  try {
    const previous = await fetchPrevious(a.previous);
    const index = buildIndex({ packagesDir: a.packages, status, repo: a.repo, commit: a.commit, previous });
    const out = join(a.out, "registry", "v1", "index.json");
    mkdirSync(dirname(out), { recursive: true });
    writeFileSync(out, JSON.stringify(index));
    console.log(`registry: ${index.packages.length} package(s), ${index.packages.reduce((s, p) => s + p.versions.length, 0)} version(s) → ${out}`);
  } catch (err) {
    console.error(err.message);
    process.exit(1);
  }
}
