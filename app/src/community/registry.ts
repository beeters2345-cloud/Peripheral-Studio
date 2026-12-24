// The community registry: a static JSON file rebuilt by the community repository on every merge.
// Fetched at most every six hours (or when asked), revalidated by the web view's HTTP cache, and
// kept in local storage so the Community section works offline with the last copy.
import kitFeatures from "../../../community-kit/features.json";
import type { RegistryIndex, RegistryPackage, RegistryVersion } from "./api";

export const features = kitFeatures;
export const REGISTRY_URL = kitFeatures.registry.index;
export const COMMUNITY_REPO = kitFeatures.registry.repository;
export const REFRESH_MS = 6 * 60 * 60 * 1000;
const KEY = "ps.community.registry.v1";

export interface Cached { index: RegistryIndex; fetched: number }

export function cached(): Cached | null {
  try {
    const c = JSON.parse(localStorage.getItem(KEY) ?? "null") as Cached | null;
    return c && c.index?.format?.startsWith("peripheral-studio-registry/") ? c : null;
  } catch {
    return null;
  }
}

export type Fetched = { index: RegistryIndex | null; fetched: number; offline: boolean; error?: string; empty?: boolean };

/** Whether this copy has ever opened the Community tab with a connection. */
export const usedBefore = () => cached() !== null;

/** The registry: the cached copy when fresh, otherwise the network (falling back to the cache). */
export async function loadRegistry(force = false): Promise<Fetched> {
  const c = cached();
  if (!force && c && Date.now() - c.fetched < REFRESH_MS) return { index: c.index, fetched: c.fetched, offline: false };
  try {
    // "no-cache": the web view revalidates with the server (ETag), so an unchanged index costs a 304.
    const r = await fetch(REGISTRY_URL, { cache: "no-cache" });
    if (r.status === 404) return { index: c?.index ?? null, fetched: Date.now(), offline: false, empty: !c };
    if (!r.ok) throw new Error(`the registry answered ${r.status}`);
    const index = (await r.json()) as RegistryIndex;
    if (!index.format?.startsWith("peripheral-studio-registry/") || !Array.isArray(index.packages)) throw new Error("the registry sent something unexpected");
    const now = Date.now();
    try { localStorage.setItem(KEY, JSON.stringify({ index, fetched: now })); } catch { /* storage full: keep working from memory */ }
    return { index, fetched: now, offline: false };
  } catch (e) {
    return { index: c?.index ?? null, fetched: c?.fetched ?? 0, offline: true, error: e instanceof Error ? e.message : String(e) };
  }
}

// ---- versions ----------------------------------------------------------------------------------

const parse = (v: string) => {
  const [core, pre] = v.split("-", 2);
  const [a, b, c] = core.split(".").map((n) => Number(n) || 0);
  return { n: [a, b, c], pre: pre ?? "" };
};

export function cmpVersion(x: string, y: string): number {
  const a = parse(x), b = parse(y);
  for (let i = 0; i < 3; i++) if (a.n[i] !== b.n[i]) return a.n[i] - b.n[i];
  if (a.pre && !b.pre) return -1;
  if (!a.pre && b.pre) return 1;
  return a.pre.localeCompare(b.pre, undefined, { numeric: true });
}

/** Semver requirement check for the forms packages use: ^, ~, >=, >, <=, <, =, exact, *. */
export function satisfies(v: string, range: string): boolean {
  return range.split(",").every((part) => {
    const r = part.trim();
    if (!r || r === "*") return true;
    const m = /^(\^|~|>=|<=|>|<|=)?\s*(\d+(?:\.\d+){0,2}(?:-[0-9A-Za-z.-]+)?)$/.exec(r);
    if (!m) return false;
    const [, op = "^", raw] = m;
    const base = raw.split("-")[0].split(".").length < 3 ? raw.replace(/^(\d+)(?:\.(\d+))?$/, (_, a, b) => `${a}.${b ?? 0}.0`) : raw;
    const c = cmpVersion(v, base);
    const [ma, mi] = parse(base).n;
    const [va, vi] = parse(v).n;
    switch (op) {
      case ">=": return c >= 0;
      case ">": return c > 0;
      case "<=": return c <= 0;
      case "<": return c < 0;
      case "=": return c === 0;
      case "~": return c >= 0 && va === ma && vi === mi;
      default: return c >= 0 && (ma > 0 ? va === ma : mi > 0 ? va === 0 && vi === mi : va === 0 && vi === 0 && parse(v).n[2] === parse(base).n[2]);
    }
  });
}

/** Versions of a package this app version can install, newest first. */
export function compatible(p: RegistryPackage, app: string | undefined): RegistryVersion[] {
  return [...p.versions].filter((v) => !app || cmpVersion(app, v.manifest.minAppVersion) >= 0).sort((a, b) => cmpVersion(b.version, a.version));
}

export const latestFor = (p: RegistryPackage, app: string | undefined): RegistryVersion | undefined => compatible(p, app)[0];

export const hex4 = (n: number) => n.toString(16).toUpperCase().padStart(4, "0");

/** Registry packages that declare these USB ids. */
export function packagesForDevice(index: RegistryIndex | null, vid: number, pid: number): RegistryPackage[] {
  if (!index) return [];
  const v = hex4(vid), p = hex4(pid);
  return index.packages.filter((pkg) => !pkg.revoked && pkg.versions.at(-1)?.manifest.devices?.some((d) => d.vid.toUpperCase() === v && d.pid.toUpperCase() === p));
}
