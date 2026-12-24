// Community state for the whole app: the registry, installed packages, and every package action
// (install, update, update all, roll back, enable, disable, uninstall), with the permission
// approval dialog. Package updates are independent of app updates.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { appInfo, hasBackend } from "../backend";
import { Button } from "../components/Controls";
import { Modal } from "../lighting/ProfileBar";
import { community, installErrorText, PERMISSION_TEXT, type FileIn, type InstallError, type Overview, type PackageView, type Permission, type RegistryIndex, type RegistryPackage, type RegistryVersion } from "./api";
import { cmpVersion, compatible, latestFor, loadRegistry, satisfies, usedBefore } from "./registry";

const AUTO_KEY = "ps.community.autoUpdate";

export interface UpdateInfo { id: string; name: string; from: string; to: RegistryVersion; addsPermissions: Permission[] }

interface Ctx {
  backend: boolean;
  app?: string;
  registry: RegistryIndex | null;
  fetched: number;
  offline: boolean;
  registryError?: string;
  refreshing: boolean;
  refresh: (force?: boolean) => Promise<void>;
  overview: Overview | null;
  reload: () => Promise<void>;
  installed: (id: string) => PackageView | undefined;
  updates: UpdateInfo[];
  busy: Record<string, string>;
  message: { tone: "info" | "warn"; text: string } | null;
  setMessage: (m: { tone: "info" | "warn"; text: string } | null) => void;
  install: (pkg: RegistryPackage, version?: RegistryVersion) => Promise<boolean>;
  updateAll: () => Promise<void>;
  rollback: (id: string, version: string) => Promise<void>;
  setEnabled: (id: string, on: boolean) => Promise<void>;
  uninstall: (id: string) => Promise<void>;
  importFolder: (path: string) => Promise<boolean>;
  autoUpdate: boolean;
  setAutoUpdate: (on: boolean) => void;
}

const CommunityCtx = createContext<Ctx | null>(null);

export function useCommunity(): Ctx {
  const c = useContext(CommunityCtx);
  if (!c) throw new Error("useCommunity outside CommunityProvider");
  return c;
}

/** Installed community effects, for the lighting editors (empty outside the provider). */
export function useCommunityEffects() {
  return useContext(CommunityCtx)?.overview?.effects ?? [];
}

type Ask = { title: string; lines: { name: string; permissions: Permission[] }[]; resolve: (ok: boolean) => void };

async function download(v: RegistryVersion): Promise<FileIn[]> {
  const out: FileIn[] = [];
  for (const f of v.files) {
    const r = await fetch(f.url, { cache: "force-cache" });
    if (!r.ok) throw new Error(`${f.path}: download failed (${r.status})`);
    const buf = new Uint8Array(await r.arrayBuffer());
    if (buf.length !== f.size) throw new Error(`${f.path}: incomplete download`);
    out.push({ path: f.path, data: Array.from(buf) });
  }
  return out;
}

export function CommunityProvider({ children }: { children: ReactNode }) {
  const backend = hasBackend();
  const [app, setApp] = useState<string>();
  const [reg, setReg] = useState<{ index: RegistryIndex | null; fetched: number; offline: boolean; error?: string }>({ index: null, fetched: 0, offline: false });
  const [refreshing, setRefreshing] = useState(false);
  const [overview, setOverview] = useState<Overview | null>(null);
  const [busy, setBusy] = useState<Record<string, string>>({});
  const [message, setMessage] = useState<{ tone: "info" | "warn"; text: string } | null>(null);
  const [ask, setAsk] = useState<Ask | null>(null);
  const [autoUpdate, setAuto] = useState(() => localStorage.getItem(AUTO_KEY) === "1");
  const overviewRef = useRef<Overview | null>(null);
  overviewRef.current = overview;

  const reload = useCallback(async () => {
    if (!backend) return;
    try { setOverview(await community.overview()); } catch (e) { setMessage({ tone: "warn", text: `Could not read installed packages: ${installErrorText(e)}` }); }
  }, [backend]);

  const refresh = useCallback(async (force = false) => {
    setRefreshing(true);
    const r = await loadRegistry(force);
    setReg(r);
    setRefreshing(false);
    // Revocations (and lifted revocations) apply to installed copies at once.
    if (backend && r.index && !r.offline) {
      const revoked = Object.fromEntries(r.index.packages.filter((p) => p.revoked).map((p) => [p.id, p.revoked as string]));
      try { if (await community.setRevoked(revoked)) await reload(); } catch { /* shown on the Installed page via the overview */ }
    }
  }, [backend, reload]);

  useEffect(() => {
    appInfo().then((i) => setApp(i?.version)).catch(() => {});
    reload();
    // Nothing is downloaded until the owner opens the Community tab (CommunityPage asks then) or
    // has packages, whose revocations must be noticed.
    const wanted = () => usedBefore() || !!overviewRef.current?.packages.length;
    // The web view runs while the window is open: check again when it comes back after a while.
    const onShow = () => { if (document.visibilityState === "visible" && wanted()) void refresh(false); };
    onShow();
    document.addEventListener("visibilitychange", onShow);
    return () => document.removeEventListener("visibilitychange", onShow);
  }, [reload, refresh]);

  const hasPackages = !!overview?.packages.length;
  useEffect(() => { if (hasPackages) void refresh(false); }, [hasPackages, refresh]);

  const installed = useCallback((id: string) => overview?.packages.find((p) => p.id === id), [overview]);

  const updates = useMemo<UpdateInfo[]>(() => {
    if (!overview || !reg.index) return [];
    const out: UpdateInfo[] = [];
    for (const p of overview.packages) {
      if (p.state.source !== "registry" || p.state.revoked) continue;
      const rp = reg.index.packages.find((x) => x.id === p.id);
      const to = rp && latestFor(rp, app);
      if (!to || cmpVersion(to.version, p.state.active) <= 0) continue;
      const adds = (to.manifest.permissions ?? []).filter((x) => !p.state.granted.includes(x));
      out.push({ id: p.id, name: rp!.name, from: p.state.active, to, addsPermissions: adds });
    }
    return out;
  }, [overview, reg.index, app]);

  const confirm = (title: string, lines: Ask["lines"]) => new Promise<boolean>((resolve) => setAsk({ title, lines, resolve }));

  /** Installs one version, its missing dependencies first, asking for any new permission once. */
  const installVersion = useCallback(async (pkg: RegistryPackage, v: RegistryVersion, silent = false): Promise<boolean> => {
    if (!backend || !reg.index) return false;
    const plan: { pkg: RegistryPackage; v: RegistryVersion }[] = [];
    const seen = new Set<string>();
    const walk = (p: RegistryPackage, ver: RegistryVersion) => {
      if (seen.has(p.id)) return;
      seen.add(p.id);
      for (const [dep, range] of Object.entries(ver.manifest.dependencies ?? {})) {
        const have = overviewRef.current?.packages.find((x) => x.id === dep);
        if (have && have.state.enabled && satisfies(have.state.active, range)) continue;
        const dp = reg.index!.packages.find((x) => x.id === dep && !x.revoked);
        const dv = dp && compatible(dp, app).find((x) => satisfies(x.version, range));
        if (!dp || !dv) throw new Error(`needs ${dep} ${range}, which the registry does not offer for this version of Peripheral Studio`);
        walk(dp, dv);
      }
      plan.push({ pkg: p, v: ver });
    };
    try { walk(pkg, v); } catch (e) { setMessage({ tone: "warn", text: `${pkg.name}: ${e instanceof Error ? e.message : e}` }); return false; }

    const lines = plan.map(({ pkg: p, v: ver }) => {
      const granted = overviewRef.current?.packages.find((x) => x.id === p.id)?.state.granted ?? [];
      return { name: p.name, permissions: (ver.manifest.permissions ?? []).filter((x) => !granted.includes(x)) };
    });
    if (lines.some((l) => l.permissions.length) || plan.length > 1) {
      if (silent) return false; // automatic updates never approve anything on the user's behalf
      const ok = await confirm(plan.length > 1 ? `Install ${pkg.name} and what it needs` : `Install ${pkg.name}`, lines);
      if (!ok) return false;
    }
    for (const [i, { pkg: p, v: ver }] of plan.entries()) {
      setBusy((b) => ({ ...b, [p.id]: "Downloading…" }));
      try {
        const files = await download(ver);
        setBusy((b) => ({ ...b, [p.id]: "Checking and installing…" }));
        await community.install({ files, expected: ver.files.map(({ path, sha256, size }) => ({ path, sha256, size })), id: p.id, version: ver.version, approve: lines[i].permissions, source: "registry" });
      } catch (e) {
        setMessage({ tone: "warn", text: `${p.name} was not installed: ${e instanceof Error ? e.message : installErrorText(e)}` });
        setBusy((b) => { const { [p.id]: _, ...rest } = b; return rest; });
        await reload();
        return false;
      }
      setBusy((b) => { const { [p.id]: _, ...rest } = b; return rest; });
    }
    await reload();
    return true;
  }, [backend, reg.index, app, reload]);

  const install = useCallback(async (pkg: RegistryPackage, version?: RegistryVersion) => {
    const v = version ?? latestFor(pkg, app);
    if (!v) { setMessage({ tone: "warn", text: `${pkg.name} needs a newer Peripheral Studio.` }); return false; }
    const ok = await installVersion(pkg, v);
    if (ok) setMessage({ tone: "info", text: `${pkg.name} ${v.version} installed.` });
    return ok;
  }, [installVersion, app]);

  const updateAll = useCallback(async () => {
    let n = 0;
    for (const u of updates) {
      const rp = reg.index?.packages.find((x) => x.id === u.id);
      if (rp && (await installVersion(rp, u.to))) n++;
    }
    setMessage({ tone: "info", text: n ? `${n} package${n === 1 ? "" : "s"} updated.` : "Nothing was updated." });
  }, [updates, reg.index, installVersion]);

  // Optional automatic updates: only those that need no new permission.
  const autoRan = useRef("");
  useEffect(() => {
    if (!autoUpdate || !updates.length) return;
    const key = updates.map((u) => `${u.id}@${u.to.version}`).join(",");
    if (autoRan.current === key) return;
    autoRan.current = key;
    (async () => {
      for (const u of updates.filter((x) => !x.addsPermissions.length)) {
        const rp = reg.index?.packages.find((x) => x.id === u.id);
        if (rp) await installVersion(rp, u.to, true);
      }
    })();
  }, [autoUpdate, updates, reg.index, installVersion]);

  const act = useCallback(async (id: string, label: string, f: () => Promise<unknown>, done?: string) => {
    setBusy((b) => ({ ...b, [id]: label }));
    try { await f(); if (done) setMessage({ tone: "info", text: done }); } catch (e) { setMessage({ tone: "warn", text: installErrorText(e) }); }
    setBusy((b) => { const { [id]: _, ...rest } = b; return rest; });
    await reload();
  }, [reload]);

  const importFolder = useCallback(async (path: string) => {
    try {
      await community.importFolder(path, []);
    } catch (e) {
      const err = e as InstallError;
      if (err?.kind !== "needs_permissions") { setMessage({ tone: "warn", text: `Not imported: ${installErrorText(e)}` }); return false; }
      const ok = await confirm("Import development package", [{ name: path.split(/[\\/]/).pop() ?? path, permissions: err.permissions }]);
      if (!ok) return false;
      try { await community.importFolder(path, err.permissions); } catch (e2) { setMessage({ tone: "warn", text: `Not imported: ${installErrorText(e2)}` }); return false; }
    }
    setMessage({ tone: "info", text: "Imported as a development package." });
    await reload();
    return true;
  }, [reload]);

  const value: Ctx = {
    backend, app, registry: reg.index, fetched: reg.fetched, offline: reg.offline, registryError: reg.error, refreshing, refresh,
    overview, reload, installed, updates, busy, message, setMessage, install, updateAll,
    rollback: (id, version) => act(id, "Switching version…", () => community.activate(id, version), `Now using version ${version}.`),
    setEnabled: (id, on) => act(id, on ? "Enabling…" : "Disabling…", () => community.setEnabled(id, on)),
    uninstall: (id) => act(id, "Removing…", () => community.uninstall(id), "Package removed."),
    importFolder,
    autoUpdate,
    setAutoUpdate: (on) => { localStorage.setItem(AUTO_KEY, on ? "1" : "0"); setAuto(on); },
  };

  return (
    <CommunityCtx.Provider value={value}>
      {children}
      {ask && (
        <Modal title={ask.title} onClose={() => { ask.resolve(false); setAsk(null); }}>
          {ask.lines.map((l) => (
            <div key={l.name} className="cm-perm">
              {ask.lines.length > 1 && <div className="cm-perm-name">{l.name}</div>}
              {l.permissions.length ? l.permissions.map((p) => (
                <div key={p} className="cm-perm-row"><strong>{PERMISSION_TEXT[p].label}</strong><span className="muted small">{PERMISSION_TEXT[p].meaning}</span></div>
              )) : <span className="muted small">Needs no permissions.</span>}
            </div>
          ))}
          <p className="muted small">Community packages are data and sandboxed effects: they cannot run programs, read files or use the network. You can remove them at any time.</p>
          <div className="modal-actions">
            <Button onClick={() => { ask.resolve(false); setAsk(null); }}>Cancel</Button>
            <Button primary onClick={() => { ask.resolve(true); setAsk(null); }}>Allow and install</Button>
          </div>
        </Modal>
      )}
    </CommunityCtx.Provider>
  );
}
