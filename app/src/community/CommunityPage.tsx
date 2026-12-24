// The Community section: discover, install and manage community packages, and create new ones
// with the AI prompt generator. Everything shown comes from the real registry and the real
// package store; nothing is invented (no download counts, ratings or activity).
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card, Notice } from "../components/Blocks";
import { Button, Field, Select, Toggle } from "../components/Controls";
import { ColorDropdown } from "../components/ColorPicker";
import { CopyIcon, Download, EffectIcon, External, Refresh, Search, Shield } from "../components/Icons";
import { api, newId, normScene, type Desk, type Layer } from "../lighting/api";
import { defaultPower } from "../lighting/state";
import { clampRect, newDesk } from "../desk/desk";
import type { DeviceInfo } from "../types";
import { community, LEVEL_TEXT, PERMISSION_TEXT, scriptValues, textFile, type Category, type DeskFile, type Level, type PackageView, type ProfileFile, type RegistryPackage, type RegistryVersion } from "./api";
import { EffectPreview } from "./Preview";
import { deviceValues, makePrompt, PROMPTS, type PromptKind } from "./kit";
import { cmpVersion, COMMUNITY_REPO, compatible, features, hex4, latestFor, packagesForDevice } from "./registry";
import { useCommunity } from "./state";

export type CommunityTab = "discover" | "devices" | "effects" | "layouts" | "profiles" | "integrations" | "installed" | "updates" | "create" | "contributions" | "developer";

export const COMMUNITY_TABS: { id: CommunityTab; label: string }[] = [
  { id: "discover", label: "Discover" },
  { id: "devices", label: "Devices" },
  { id: "effects", label: "RGB Effects" },
  { id: "layouts", label: "Layouts" },
  { id: "profiles", label: "Profiles" },
  { id: "integrations", label: "Integrations" },
  { id: "installed", label: "Installed" },
  { id: "updates", label: "Updates" },
  { id: "create", label: "Create" },
  { id: "contributions", label: "My Contributions" },
  { id: "developer", label: "Developer" },
];

const REPO_URL = `https://github.com/${COMMUNITY_REPO}`;
const MAIN_REPO = "https://github.com/beeters2345-cloud/Peripheral-Studio";
const open = (url: string) => { invoke("open_project_page", { url }).catch(() => {}); };
const docUrl = (path: string) => `${MAIN_REPO}/blob/alpha/${path}`;
const ago = (ms: number) => {
  if (!ms) return "never";
  const m = Math.round((Date.now() - ms) / 60000);
  return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 48 * 60 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} days ago`;
};
const date = (iso: string) => new Date(iso).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });

export function CommunityPage({ tab, devices, onTab }: { tab: CommunityTab; devices: DeviceInfo[]; onTab: (t: CommunityTab) => void }) {
  const c = useCommunity();
  const { refresh } = c;
  // Opening this tab is what allows the first download of the package list.
  useEffect(() => { void refresh(false); }, [refresh]);
  const [detail, setDetail] = useState<string | null>(null);
  const [createFor, setCreateFor] = useState<{ kind: string; device?: DeviceInfo } | null>(null);
  useEffect(() => setDetail(null), [tab]);
  const pkg = detail ? c.registry?.packages.find((p) => p.id === detail) : undefined;
  const create = (kind: string, device?: DeviceInfo) => { setCreateFor({ kind, device }); onTab("create"); };

  let body: ReactNode = null;
  if (detail) body = <PackageDetail id={detail} pkg={pkg} devices={devices} onBack={() => setDetail(null)} onOpen={setDetail} />;
  else switch (tab) {
    case "discover": body = <Discover devices={devices} onOpen={setDetail} onTab={onTab} onCreate={create} />; break;
    case "devices": case "effects": case "layouts": case "profiles": body = <Browse key={tab} category={tab} onOpen={setDetail} onCreate={create} />; break;
    case "integrations": body = <Integrations onCreate={create} />; break;
    case "installed": body = <Installed onOpen={setDetail} />; break;
    case "updates": body = <Updates onOpen={setDetail} />; break;
    case "create": body = <Create key={createFor ? `${createFor.kind}/${createFor.device?.id ?? ""}` : "none"} devices={devices} initial={createFor} />; break;
    case "contributions": body = <Contributions onTab={onTab} />; break;
    case "developer": body = <Developer />; break;
  }
  return (
    <div className="cm">
      <StatusLine />
      {c.message && (
        <div className={`cm-message${c.message.tone === "warn" ? " warn" : ""}`} role="status">
          <span>{c.message.text}</span>
          <button className="iconbtn" aria-label="Dismiss" onClick={() => c.setMessage(null)}>×</button>
        </div>
      )}
      {body}
    </div>
  );
}

function StatusLine() {
  const c = useCommunity();
  const n = c.registry?.packages.filter((p) => p.listed).length ?? 0;
  return (
    <div className="cm-status">
      <span className={`syncdot${c.offline ? " warn" : c.registry ? " ok" : ""}`} />
      <span className="cm-status-text">
        {c.refreshing ? "Checking the community registry…"
          : c.offline ? `Offline: ${c.registry ? `showing the copy from ${ago(c.fetched)}` : "the registry could not be reached"}${c.registryError ? ` (${c.registryError})` : ""}.`
          : c.registry ? `${n} package${n === 1 ? "" : "s"} in the community registry · checked ${ago(c.fetched)}`
          : "The community registry has no packages yet."}
        {!c.backend && " · Installing needs the Peripheral Studio app."}
      </span>
      <button className="iconbtn" title="Check the registry now" aria-label="Check the registry now" disabled={c.refreshing} onClick={() => c.refresh(true)}><Refresh size={16} /></button>
    </div>
  );
}

function LevelBadge({ level }: { level: Level }) {
  const strong = level === "official" || level === "community-verified";
  return <span className={`badge cm-level ${level}${strong ? " usable" : ""}`} title={features.verification.find((v) => v.id === level)?.meaning}>{LEVEL_TEXT[level]}</span>;
}

function CategoryIcon({ category }: { category: Category }) {
  const t = category === "devices" ? "static" : category === "layouts" ? "gradient" : category === "profiles" ? "wave" : category === "effects" ? "script" : "ambient";
  return <EffectIcon type={t} size={34} />;
}

function PackageCard({ p, onOpen }: { p: RegistryPackage; onOpen: (id: string) => void }) {
  const c = useCommunity();
  const inst = c.installed(p.id);
  const v = latestFor(p, c.app) ?? p.versions[p.versions.length - 1];
  const fx = v.effects[0];
  const params = useMemo(() => (fx ? scriptValues(fx.params) : {}), [fx]);
  return (
    <button className="cm-card" onClick={() => onOpen(p.id)}>
      {p.category === "effects" && fx ? <EffectPreview source={fx.source} params={params} height={96} label={false} /> : <div className="cm-card-art"><CategoryIcon category={p.category} /></div>}
      <div className="cm-card-body">
        <div className="cm-card-title"><span className="ellipsis">{p.name}</span>{inst && <span className="badge usable">{inst.state.active === p.latest ? "Installed" : `Installed ${inst.state.active}`}</span>}</div>
        <div className="cm-card-meta"><LevelBadge level={p.verification} /><span>{p.author.name}</span><span>v{p.latest}</span></div>
        <p className="cm-card-desc">{p.description}</p>
      </div>
    </button>
  );
}

function Empty({ title, children }: { title: string; children?: ReactNode }) {
  return <div className="cm-empty"><h3 className="card-title">{title}</h3>{children && <div className="muted small">{children}</div>}</div>;
}

function search(list: RegistryPackage[], q: string) {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  return list.filter((p) => {
    const m = p.versions[p.versions.length - 1]?.manifest;
    const hay = [p.id, p.name, p.description, p.author.name, ...(p.tags ?? []), ...(m?.devices ?? []).flatMap((d) => [d.name ?? "", `${d.vid}:${d.pid}`])].join(" ").toLowerCase();
    return words.every((w) => hay.includes(w));
  });
}

function SearchBox({ value, onChange, placeholder }: { value: string; onChange: (v: string) => void; placeholder: string }) {
  return (
    <label className="cm-search">
      <Search size={16} />
      <input className="text" value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} aria-label="Search" />
    </label>
  );
}

// ---- Discover ------------------------------------------------------------------------------------

function Discover({ devices, onOpen, onTab, onCreate }: { devices: DeviceInfo[]; onOpen: (id: string) => void; onTab: (t: CommunityTab) => void; onCreate: (kind: string, d?: DeviceInfo) => void }) {
  const c = useCommunity();
  const [q, setQ] = useState("");
  const all = (c.registry?.packages ?? []).filter((p) => p.listed && !p.revoked);
  const hits = q.trim() ? search(all, q) : [];
  const recent = [...all].sort((a, b) => b.updated.localeCompare(a.updated)).slice(0, 6);
  return (
    <>
      <div className="cm-hero">
        <h2>Community</h2>
        <p className="muted">Device support, layouts, RGB effects and profiles made by Peripheral Studio users, free and open source. Every package is checked before it reaches you and installs without restarting.</p>
        <SearchBox value={q} onChange={setQ} placeholder="Search packages, devices, authors and tags" />
      </div>
      {q.trim() ? (
        hits.length ? <div className="cm-grid">{hits.map((p) => <PackageCard key={p.id} p={p} onOpen={onOpen} />)}</div>
          : <Empty title="Nothing found">No package matches “{q}”. You can make one: <a onClick={() => onTab("create")}>open the prompt generator</a>.</Empty>
      ) : (
        <>
          <DeviceMatches devices={devices} onOpen={onOpen} onCreate={onCreate} />
          <h3 className="cm-h">Recently updated</h3>
          {recent.length ? <div className="cm-grid">{recent.map((p) => <PackageCard key={p.id} p={p} onOpen={onOpen} />)}</div>
            : <Empty title="No packages yet">{c.offline ? "The registry could not be reached and there is no saved copy yet." : "The registry is empty. Be the first: open Create."}</Empty>}
          <h3 className="cm-h">Browse</h3>
          <div className="cm-cats">
            {features.categories.map((cat) => (
              <button key={cat.id} className="cm-cat" onClick={() => onTab(cat.id as CommunityTab)}>
                <span className="cm-cat-label">{cat.label}</span>
                <span className="muted small">{cat.summary}</span>
                <span className="cm-cat-count">{cat.status === "planned" ? "Planned" : `${all.filter((p) => p.category === cat.id).length} packages`}</span>
              </button>
            ))}
          </div>
        </>
      )}
    </>
  );
}

/** Connected devices Peripheral Studio cannot light yet: matching packages by USB id, or an offer
 *  to create support. */
function DeviceMatches({ devices, onOpen, onCreate }: { devices: DeviceInfo[]; onOpen: (id: string) => void; onCreate: (kind: string, d?: DeviceInfo) => void }) {
  const c = useCommunity();
  const lacking = devices.filter((d) => !d.lighting && d.kind !== "receiver");
  if (!lacking.length) return null;
  return (
    <>
      <h3 className="cm-h">Your devices</h3>
      <div className="cm-devices">
        {lacking.map((d) => {
          const matches = packagesForDevice(c.registry, d.vid, d.pid);
          return (
            <Card key={d.id} className="cm-device">
              <div className="cm-device-name">{d.name}</div>
              <div className="muted small">USB {hex4(d.vid)}:{hex4(d.pid)} · {d.definition ? "recognised, no lighting control yet" : "not in the device database"}</div>
              {matches.length ? (
                <div className="cm-device-matches">
                  {matches.map((p) => (
                    <button key={p.id} className="cm-row" onClick={() => onOpen(p.id)}>
                      <span className="ellipsis">{p.name}</span><LevelBadge level={p.verification} />
                      {c.installed(p.id) ? <span className="badge usable">Installed</span> : <span className="muted small">View</span>}
                    </button>
                  ))}
                </div>
              ) : <p className="muted small">No community package for this device yet.</p>}
              <div className="cm-actions"><Button onClick={() => onCreate("device-compatibility", d)}>Create support for this device</Button></div>
            </Card>
          );
        })}
      </div>
    </>
  );
}

// ---- Browse --------------------------------------------------------------------------------------

function Browse({ category, onOpen, onCreate }: { category: Category; onOpen: (id: string) => void; onCreate: (kind: string) => void }) {
  const c = useCommunity();
  const [q, setQ] = useState("");
  const [level, setLevel] = useState<string>("all");
  const [shown, setShown] = useState<string>("all");
  const [sort, setSort] = useState<string>("updated");
  const cat = features.categories.find((x) => x.id === category)!;
  let list = (c.registry?.packages ?? []).filter((p) => p.category === category && p.listed && !p.revoked);
  if (q.trim()) list = search(list, q);
  if (level !== "all") list = list.filter((p) => p.verification === level);
  if (shown !== "all") list = list.filter((p) => !!c.installed(p.id) === (shown === "installed"));
  list = [...list].sort((a, b) => (sort === "name" ? a.name.localeCompare(b.name) : sort === "new" ? b.created.localeCompare(a.created) : b.updated.localeCompare(a.updated)));
  const prompt = PROMPTS.find((p) => p.file === cat.prompt);
  const filtered = q.trim() !== "" || level !== "all" || shown !== "all";
  return (
    <>
      <div className="cm-head">
        <div>
          <h2>{cat.label}</h2>
          <p className="muted small">{cat.summary}</p>
        </div>
        {prompt && <Button onClick={() => onCreate(prompt.id)}>Create</Button>}
      </div>
      <div className="cm-filters">
        <SearchBox value={q} onChange={setQ} placeholder={`Search ${cat.label.toLowerCase()}`} />
        <Select value={level} width={190} onChange={setLevel} options={[{ value: "all", label: "Any verification" }, ...features.verification.filter((v) => v.id !== "revoked").map((v) => ({ value: v.id, label: v.label }))]} />
        <Select value={shown} width={160} onChange={setShown} options={[{ value: "all", label: "All" }, { value: "installed", label: "Installed" }, { value: "available", label: "Not installed" }]} />
        <Select value={sort} width={170} onChange={setSort} options={[{ value: "updated", label: "Recently updated" }, { value: "new", label: "Newest" }, { value: "name", label: "Name" }]} />
      </div>
      {list.length ? <div className="cm-grid">{list.map((p) => <PackageCard key={p.id} p={p} onOpen={onOpen} />)}</div>
        : <Empty title={filtered ? "Nothing matches these filters" : `No ${cat.label.toLowerCase()} yet`}>
            {prompt && !filtered ? <>The prompt generator can help you make one: <a onClick={() => onCreate(prompt.id)}>{prompt.label}</a>.</> : null}
          </Empty>}
    </>
  );
}

// ---- Package detail ------------------------------------------------------------------------------

function PackageDetail({ id, pkg, devices, onBack, onOpen }: { id: string; pkg?: RegistryPackage; devices: DeviceInfo[]; onBack: () => void; onOpen: (id: string) => void }) {
  const c = useCommunity();
  const inst = c.installed(id);
  const busy = c.busy[id];
  if (!pkg) {
    return (
      <>
        <button className="cm-back" onClick={onBack}>‹ Back</button>
        <Empty title={inst?.manifest?.name ?? id}>{inst ? "This package is not in the registry (a development package, or one removed from the registry). Manage it on the Installed page." : "This package is not in the registry."}</Empty>
      </>
    );
  }
  const versions = compatible(pkg, c.app);
  const latest = versions[0];
  const shownVersion = latest ?? pkg.versions[pkg.versions.length - 1];
  const m = shownVersion.manifest;
  const canUpdate = !!inst && !!latest && cmpVersion(latest.version, inst.state.active) > 0 && inst.state.source === "registry";
  return (
    <div className="cm-detail">
      <button className="cm-back" onClick={onBack}>‹ Back</button>
      <div className="cm-detail-head">
        <div className="cm-detail-art"><CategoryIcon category={pkg.category} /></div>
        <div className="cm-detail-title">
          <h2>{pkg.name}</h2>
          <div className="cm-card-meta"><LevelBadge level={pkg.verification} /><span>by {pkg.author.name}</span><span>v{pkg.latest}</span><span>updated {date(pkg.updated)}</span><span>{m.license}</span></div>
        </div>
        <div className="cm-detail-actions">
          {!c.backend ? <span className="muted small">Install from the Peripheral Studio app.</span>
            : pkg.revoked ? <span className="badge">Revoked</span>
            : busy ? <span className="muted small">{busy}</span>
            : !latest ? <span className="muted small">Needs Peripheral Studio {pkg.versions[pkg.versions.length - 1].manifest.minAppVersion} or newer.</span>
            : !inst ? <Button primary onClick={() => { c.install(pkg, latest); }}>Install</Button>
            : <>
                {canUpdate && <Button primary onClick={() => { c.install(pkg, latest); }}>Update to {latest.version}</Button>}
                <Toggle checked={inst.state.enabled} onChange={(on) => { c.setEnabled(id, on); }} label={inst.state.enabled ? "Enabled" : "Disabled"} />
                <Button onClick={() => { c.uninstall(id); }}>Uninstall</Button>
              </>}
        </div>
      </div>
      {pkg.revoked && <Notice tone="warn"><strong>Revoked by the maintainers:</strong> {pkg.revoked}. Installed copies no longer load.</Notice>}
      {pkg.note && <Notice>{pkg.note}</Notice>}
      {inst?.problem && <Notice tone="warn">{inst.problem}</Notice>}
      <p className="cm-detail-desc">{m.description}</p>

      {shownVersion.effects.map((e) => <EffectDetail key={e.path} effect={e} />)}
      {shownVersion.profiles.map((p) => <ProfileDetail key={p.path} profile={p} installed={!!inst?.active} devices={devices} />)}

      <div className="cm-detail-grid">
        <Card title="Details">
          <Field label="Package id"><span className="mono small">{pkg.id}</span></Field>
          <Field label="Contents"><span className="small">{m.contents.map((x) => x.kind.replace(/-/g, " ")).join(", ")}</span></Field>
          {!!m.devices?.length && <Field label="Devices"><span className="small">{m.devices.map((d) => `${d.name ?? "Device"} (${d.vid}:${d.pid})`).join(", ")}</span></Field>}
          {!!Object.keys(m.dependencies ?? {}).length && (
            <Field label="Needs"><span className="small">{Object.entries(m.dependencies ?? {}).map(([d, r]) => <a key={d} onClick={() => onOpen(d)}>{d} {r} </a>)}</span></Field>
          )}
          <Field label="Works with"><span className="small">Peripheral Studio {m.minAppVersion} or newer{m.platforms?.length ? ` on ${m.platforms.join(", ")}` : ""}</span></Field>
          <Field label="Source"><a onClick={() => open(`${REPO_URL}/tree/main/packages/${pkg.category}/${pkg.id}`)}>View on GitHub <External size={12} /></a></Field>
        </Card>
        <Card title="Permissions">
          {(m.permissions ?? []).length ? (m.permissions ?? []).map((p) => (
            <div key={p} className="cm-perm-row"><strong>{PERMISSION_TEXT[p].label}</strong><span className="muted small">{PERMISSION_TEXT[p].meaning}</span></div>
          )) : <p className="muted small">Needs no permissions.</p>}
          <p className="muted small cm-inline"><Shield size={13} /> Data and sandboxed effects only: no programs, files, network or device writes.</p>
        </Card>
        <Card title="Testing and known issues">
          <p className="small">{m.testing ?? "The author did not describe how it was tested."}</p>
          {(m.knownIssues ?? []).length > 0 && <ul className="cm-list small">{(m.knownIssues ?? []).map((k) => <li key={k}>{k}</li>)}</ul>}
        </Card>
        <Card title="Versions">
          {[...pkg.versions].reverse().map((v) => {
            const isActive = inst?.state.active === v.version;
            const local = inst?.state.versions.includes(v.version);
            const ok = cmpVersion(c.app ?? "999.0.0", v.manifest.minAppVersion) >= 0;
            return (
              <div key={v.version} className="cm-version">
                <span className="cm-version-n">{v.version}</span>
                <span className="muted small">{date(v.published)}{v.manifest.changelog ? ` · ${v.manifest.changelog}` : ""}</span>
                {isActive ? <span className="badge usable">In use</span>
                  : !c.backend || !inst || busy || pkg.revoked ? null
                  : local ? <Button onClick={() => { c.rollback(id, v.version); }}>Use</Button>
                  : ok ? <Button onClick={() => { c.install(pkg, v); }}>{cmpVersion(v.version, inst.state.active) < 0 ? "Roll back" : "Install"}</Button> : null}
              </div>
            );
          })}
        </Card>
      </div>
    </div>
  );
}

function EffectDetail({ effect }: { effect: RegistryVersion["effects"][number] }) {
  const [values, setValues] = useState(() => scriptValues(effect.params));
  const [only, setOnly] = useState<string>("");
  return (
    <Card title={`Preview: ${effect.name}`} extra={
      <Select value={only} width={170} onChange={setOnly} options={[{ value: "", label: "Whole desk" }, { value: "keyboard", label: "Keyboard" }, { value: "mouse", label: "Mouse" }, { value: "mousepad", label: "Mousepad" }]} />
    }>
      <EffectPreview source={effect.source} params={values} only={(only || undefined) as "keyboard" | "mouse" | "mousepad" | undefined} height={only ? 170 : 210} />
      <p className="muted small">Rendered here before installing; no device is changed. After installing, add it in Chroma Studio under <strong>Community effects</strong>, or on the desk.</p>
      {effect.params.length > 0 && (
        <div className="cm-params">
          {effect.params.map((p) => (
            <div key={p.id} className="cm-param">
              <span className="small">{p.label}</span>
              {p.type === "number" ? <input type="range" className="cs-range" aria-label={p.label} style={{ ["--pct" as string]: `${((Number(values[p.id]) - p.min) / (p.max - p.min || 1)) * 100}%` }} min={p.min} max={p.max} step={p.step ?? (p.max - p.min) / 100} value={Number(values[p.id])} onChange={(e) => setValues({ ...values, [p.id]: Number(e.target.value) })} />
                : p.type === "color" ? <ColorDropdown value={String(values[p.id])} label={p.label} onChange={(c) => setValues({ ...values, [p.id]: c })} />
                : p.type === "toggle" ? <Toggle checked={Boolean(values[p.id])} onChange={(v) => setValues({ ...values, [p.id]: v })} />
                : p.type === "choice" ? <Select compact label={p.label} value={Number(values[p.id])} options={p.options} onChange={(v) => setValues({ ...values, [p.id]: v })} />
                : <span className="cm-swatches">{(values[p.id] as string[]).map((col, i) => <i key={i} style={{ background: col }} />)}</span>}
            </div>
          ))}
        </div>
      )}
    </Card>
  );
}

const fillLayer = (l: Partial<Layer>): Layer => ({ id: newId(), name: l.name ?? "Layer", visible: l.visible ?? true, opacity: l.opacity ?? 1, blend: l.blend ?? "normal", effect: l.effect!, mask: null, group: null });

function ProfileDetail({ profile, installed, devices }: { profile: RegistryVersion["profiles"][number]; installed: boolean; devices: DeviceInfo[] }) {
  const c = useCommunity();
  const targets = devices.filter((d) => d.layout && d.adapter);
  const [target, setTarget] = useState(targets[0]?.id ?? "");
  const [busy, setBusy] = useState(false);
  const layers = profile.kind === "lighting" ? profile.data.scene.layers : profile.data.layers;
  const applyProfile = async () => {
    const d = targets.find((x) => x.id === target);
    if (!d?.adapter) return;
    setBusy(true);
    try {
      const file = profile.data as ProfileFile;
      const scene = normScene({ layers: file.scene.layers.map(fillLayer), brightness: file.scene.brightness ?? 1, groups: [] });
      const saved = await api.saveProfile({ id: "", name: file.name, adapter: d.adapter, modified: 0, lighting: { source: "studio", hardware: null, studio: scene, ...defaultPower() } });
      c.setMessage({ tone: "info", text: `Added the profile “${saved.name}” to ${d.name}. Your other profiles are unchanged; choose it from the profile list on the device page.` });
    } catch (e) { c.setMessage({ tone: "warn", text: `Not applied: ${e}` }); }
    setBusy(false);
  };
  const applyDesk = async () => {
    setBusy(true);
    try {
      const file = profile.data as DeskFile;
      const base = newDesk(devices, file.name);
      const desk: Desk = { ...base, width: file.width, height: file.height, brightness: file.brightness ?? 1, layers: file.layers.map(fillLayer) };
      const used = new Set<number>();
      desk.devices = desk.devices.map((dd) => {
        const d = devices.find((x) => x.id === dd.device);
        const kind = d?.adapter === "asus-tuf-a14" || d?.lighting?.kind === "monochrome" ? "laptop" : d?.kind === "keyboard" ? "keyboard" : d?.kind === "mousepad" ? "mousepad" : d?.kind === "mouse" ? "mouse" : "other";
        const i = file.slots.findIndex((s, k) => s.kind === kind && !used.has(k));
        if (i < 0) return dd;
        used.add(i);
        return { ...dd, ...clampRect(desk, file.slots[i]) };
      });
      const saved = await api.saveDesk({ ...desk, id: "" });
      c.setMessage({ tone: "info", text: `Created the desk “${saved.name}” with ${desk.devices.length} device${desk.devices.length === 1 ? "" : "s"}. Open it in Studio › Chroma Studio; your other desks are unchanged.` });
    } catch (e) { c.setMessage({ tone: "warn", text: `Not applied: ${e}` }); }
    setBusy(false);
  };
  return (
    <Card title={`${profile.kind === "desk" ? "Desk profile" : "Lighting profile"}: ${profile.name}`}>
      {profile.description && <p className="small">{profile.description}</p>}
      <ul className="cm-list small">{layers.map((l, i) => <li key={i}>{l.name ?? l.effect.type} · {l.effect.type === "script" ? "community effect" : l.effect.type}{l.blend && l.blend !== "normal" ? ` · ${l.blend}` : ""}</li>)}</ul>
      {profile.kind === "desk" && <p className="muted small">Places your connected devices in its {profile.data.slots.length} slots ({profile.data.slots.map((s) => s.label ?? s.kind).join(", ")}); one animation then runs across all of them.</p>}
      <div className="cm-actions">
        {!c.backend ? null : !installed ? <span className="muted small">Install the package to apply it.</span>
          : profile.kind === "lighting" ? (
            targets.length ? <>
              <Select value={target} width={240} onChange={setTarget} options={targets.map((d) => ({ value: d.id, label: d.name }))} />
              <Button primary disabled={busy || !target} onClick={applyProfile}>Add to device</Button>
            </> : <span className="muted small">Connect a device with lighting control to apply it.</span>
          ) : <Button primary disabled={busy} onClick={applyDesk}>Create desk</Button>}
      </div>
    </Card>
  );
}

// ---- Integrations --------------------------------------------------------------------------------

function Integrations({ onCreate }: { onCreate: (kind: string) => void }) {
  const cat = features.categories.find((x) => x.id === "integrations")!;
  return (
    <>
      <div className="cm-head"><div><h2>Integrations</h2><p className="muted small">{cat.summary}</p></div></div>
      <Card title="Not available yet">
        <p className="small">Integrations would need to run code, and community packages are data and sandboxed effects only. Until a sandbox exists there are no integrations to install, so none are listed here.</p>
        <p className="small">What works today: effects that react to <strong>key presses</strong> and the <strong>audio level</strong>, and profiles with <strong>Ambient Awareness</strong> (screen colours).</p>
        <h4 className="cm-h4">Planned extension points</h4>
        <ul className="cm-list small">{features.planned.map((p) => <li key={p.id}><strong>{p.label}</strong>: needs {p.needs}</li>)}</ul>
        <div className="cm-actions">
          <Button onClick={() => onCreate("integration")}>Propose an integration</Button>
          <Button onClick={() => open(docUrl(cat.docs))}>How integrations will work</Button>
        </div>
      </Card>
    </>
  );
}

// ---- Installed -----------------------------------------------------------------------------------

function Installed({ onOpen }: { onOpen: (id: string) => void }) {
  const c = useCommunity();
  if (!c.backend) return <Empty title="Installed packages">The Peripheral Studio app manages installed packages; this preview has no package store.</Empty>;
  const list = c.overview?.packages ?? [];
  return (
    <>
      <div className="cm-head"><div><h2>Installed</h2><p className="muted small">{list.length} package{list.length === 1 ? "" : "s"}. Removing a package never touches your own profiles, desks or calibration.</p></div></div>
      {(c.overview?.problems ?? []).map((p) => <Notice key={p} tone="warn">{p}</Notice>)}
      {list.length ? list.map((p) => <InstalledRow key={p.id} p={p} onOpen={onOpen} />)
        : <Empty title="Nothing installed">Browse Discover, or import a package you are developing on the Developer page.</Empty>}
    </>
  );
}

function InstalledRow({ p, onOpen }: { p: PackageView; onOpen: (id: string) => void }) {
  const c = useCommunity();
  const reg = c.registry?.packages.find((x) => x.id === p.id);
  const busy = c.busy[p.id];
  const kinds = p.manifest?.contents.map((x) => x.kind.replace(/-/g, " ")).join(", ");
  return (
    <div className={`cm-installed${p.active ? "" : " off"}`}>
      <div className="cm-installed-main">
        <div className="cm-card-title">
          <a className="ellipsis" onClick={() => onOpen(p.id)}>{p.manifest?.name ?? p.id}</a>
          {p.state.source === "development" && <span className="badge">Development</span>}
          {reg && <LevelBadge level={reg.verification} />}
          {p.state.revoked && <span className="badge">Revoked</span>}
        </div>
        <div className="muted small">{p.id} · {kinds} · {p.state.granted.length ? `allowed: ${p.state.granted.map((g) => PERMISSION_TEXT[g].label.toLowerCase()).join(", ")}` : "no permissions"}</div>
        {p.problem && <div className="cm-problem small">{p.problem}</div>}
      </div>
      <div className="cm-installed-actions">
        {busy ? <span className="muted small">{busy}</span> : <>
          {p.state.versions.length > 1
            ? <Select value={p.state.active} width={120} onChange={(v) => { c.rollback(p.id, v); }} options={[...p.state.versions].reverse().map((v) => ({ value: v, label: `v${v}` }))} />
            : <span className="muted small">v{p.state.active}</span>}
          <Toggle checked={p.state.enabled} onChange={(on) => { c.setEnabled(p.id, on); }} />
          <Button onClick={() => { c.uninstall(p.id); }}>Uninstall</Button>
        </>}
      </div>
    </div>
  );
}

// ---- Updates -------------------------------------------------------------------------------------

function Updates({ onOpen }: { onOpen: (id: string) => void }) {
  const c = useCommunity();
  return (
    <>
      <div className="cm-head">
        <div><h2>Package updates</h2><p className="muted small">Separate from Peripheral Studio's own updates (Settings › Updates). The registry was checked {ago(c.fetched)}; while the window is open it is checked again every six hours.</p></div>
        <div className="cm-actions">
          <Button onClick={() => { c.refresh(true); }} disabled={c.refreshing}>Check now</Button>
          <Button primary onClick={() => { c.updateAll(); }} disabled={!c.updates.length || !c.backend}>Update all</Button>
        </div>
      </div>
      <Card>
        <Toggle checked={c.autoUpdate} onChange={c.setAutoUpdate} label="Install package updates automatically" />
        <p className="muted small">Only updates that ask for no new permission are installed automatically; the others wait here for your approval. Earlier versions are kept so you can roll back on the Installed page.</p>
      </Card>
      {c.updates.length ? c.updates.map((u) => (
        <div key={u.id} className="cm-installed">
          <div className="cm-installed-main">
            <div className="cm-card-title"><a onClick={() => onOpen(u.id)}>{u.name}</a></div>
            <div className="muted small">{u.from} → {u.to.version}{u.to.manifest.changelog ? ` · ${u.to.manifest.changelog}` : ""}</div>
            {u.addsPermissions.length > 0 && <div className="cm-problem small">Asks for a new permission: {u.addsPermissions.map((p) => PERMISSION_TEXT[p].label).join(", ")}</div>}
          </div>
          <div className="cm-installed-actions">
            {c.busy[u.id] ? <span className="muted small">{c.busy[u.id]}</span> : <Button onClick={() => { const rp = c.registry?.packages.find((x) => x.id === u.id); if (rp) c.install(rp, u.to); }}>Update</Button>}
          </div>
        </div>
      )) : <Empty title="Everything is up to date">{c.offline ? "Offline: updates are checked when the registry can be reached." : "No installed package has a newer version."}</Empty>}
    </>
  );
}

// ---- Create: the AI prompt generator ------------------------------------------------------------

function Create({ devices, initial }: { devices: DeviceInfo[]; initial: { kind: string; device?: DeviceInfo } | null }) {
  const c = useCommunity();
  const platform = useMemo(() => (navigator.userAgent.includes("Windows") ? "Windows" : navigator.userAgent.includes("Linux") ? "Linux" : ""), []);
  const fromDevice = (k: PromptKind, id: string): Record<string, string> => {
    const d = devices.find((x) => x.id === id);
    if (!d) return {};
    const all: Record<string, string> = { ...deviceValues(d, platform), DEVICE_MODEL: d.name, DEVICE_ID: d.definition ?? "", APP_VERSION: c.app ?? "" };
    return Object.fromEntries(Object.entries(all).filter(([key]) => k.fields.some((f) => f.name === key)));
  };
  const first = PROMPTS.find((p) => p.id === initial?.kind) ?? null;
  const [kind, setKind] = useState<PromptKind | null>(first);
  const [device, setDevice] = useState<string>(initial?.device?.id ?? "");
  const [values, setValues] = useState<Record<string, string>>(() => (first && initial?.device ? fromDevice(first, initial.device.id) : {}));
  const [prompt, setPrompt] = useState(() => (first ? makePrompt(first, values) : ""));
  const [copied, setCopied] = useState(false);
  useEffect(() => { if (kind) setPrompt(makePrompt(kind, values)); }, [kind, values]);

  if (!kind) {
    return (
      <>
        <div className="cm-hero"><h2>What would you like to create?</h2><p className="muted">Pick one, and Peripheral Studio writes a detailed prompt for an AI coding assistant (Claude Code or similar) that guides it through research, building, testing and submitting. Prompts are written on this computer; no AI service is contacted.</p></div>
        <div className="cm-cats">
          {PROMPTS.map((p) => (
            <button key={p.id} className="cm-cat" onClick={() => { setKind(p); setValues(device ? fromDevice(p, device) : {}); }}>
              <span className="cm-cat-label">{p.label}</span>
              <span className="muted small">{p.summary}</span>
            </button>
          ))}
        </div>
      </>
    );
  }
  const copy = async () => {
    try { await navigator.clipboard.writeText(prompt); setCopied(true); setTimeout(() => setCopied(false), 1600); }
    catch { c.setMessage({ tone: "warn", text: "Copying was refused; select the prompt text and copy it with Ctrl+C." }); }
  };
  const exportPrompt = async () => {
    try {
      const { open: pick } = await import("@tauri-apps/plugin-dialog");
      const dir = await pick({ directory: true, title: "Folder for the prompt" });
      if (typeof dir !== "string") return;
      await community.writeFolder(dir, [textFile(`peripheral-studio-${kind.id}-prompt.md`, prompt)]);
      c.setMessage({ tone: "info", text: `Saved peripheral-studio-${kind.id}-prompt.md in ${dir}.` });
    } catch (e) { c.setMessage({ tone: "warn", text: `Not saved: ${e}` }); }
  };
  const withDevice = kind.fields.some((f) => ["VID_PID", "DEVICE_NAME", "DEVICE_MODEL"].includes(f.name));
  return (
    <div className="cm-create">
      <button className="cm-back" onClick={() => setKind(null)}>‹ All prompts</button>
      <div className="cm-head"><div><h2>{kind.label}</h2><p className="muted small">{kind.summary} Fields left empty are marked for the assistant to find out. Personal details (user folders, e-mail addresses, serial numbers) are removed automatically.</p></div></div>
      <div className="cm-create-grid">
        <Card title="Details">
          {withDevice && devices.length > 0 && (
            <Field label="Fill in from a connected device">
              <Select value={device} width={260} onChange={(v) => { setDevice(v); setValues((old) => ({ ...old, ...fromDevice(kind, v) })); }} options={[{ value: "", label: "Choose a device…" }, ...devices.map((d) => ({ value: d.id, label: d.name }))]} />
            </Field>
          )}
          {kind.fields.map((f) => (
            <label key={f.name} className="cm-input">
              <span className="small">{f.label}</span>
              {f.name === "DIAGNOSTICS" || f.name === "PROBLEM" || f.name.includes("DESCRIPTION")
                ? <textarea className="text" rows={3} value={values[f.name] ?? ""} placeholder={f.hint} onChange={(e) => setValues({ ...values, [f.name]: e.target.value })} />
                : <input className="text" value={values[f.name] ?? ""} placeholder={f.hint} onChange={(e) => setValues({ ...values, [f.name]: e.target.value })} />}
            </label>
          ))}
        </Card>
        <Card title="Prompt" extra={<span className="muted small">{prompt.length.toLocaleString()} characters</span>}>
          <textarea className="text cm-prompt" readOnly value={prompt} aria-label="Generated prompt" />
          <div className="cm-actions">
            <Button primary onClick={copy}><span className="cm-inline"><CopyIcon size={14} /> {copied ? "Copied" : "Copy"}</span></Button>
            {c.backend && <Button onClick={exportPrompt}><span className="cm-inline"><Download size={14} /> Export</span></Button>}
            <Button onClick={() => setPrompt(makePrompt(kind, values))}>Regenerate</Button>
            {kind.docs && <Button onClick={() => open(docUrl(kind.docs!))}>View documentation</Button>}
            {kind.example && kind.folder && <Button onClick={() => open(`${REPO_URL}/tree/main/${kind.folder}/${kind.example}`)}>View example</Button>}
            <Button onClick={() => open(`${REPO_URL}/blob/main/CONTRIBUTING.md`)}>Contribution guide</Button>
          </div>
          <p className="muted small">Paste it into your AI assistant. It explains each step and asks you before installing anything, forking, pushing or opening a pull request.</p>
        </Card>
      </div>
    </div>
  );
}

// ---- My contributions ----------------------------------------------------------------------------

function categoryOf(p: PackageView): Category {
  const kinds = p.manifest?.contents.map((x) => x.kind) ?? [];
  if (kinds.includes("device-definition")) return "devices";
  if (kinds.length && kinds.every((k) => k === "device-layout")) return "layouts";
  if (kinds.length && kinds.every((k) => k === "lighting-effect")) return "effects";
  return "profiles";
}

function Contributions({ onTab }: { onTab: (t: CommunityTab) => void }) {
  const c = useCommunity();
  const dev = (c.overview?.packages ?? []).filter((p) => p.state.source === "development");
  const [working, setWorking] = useState<string | null>(null);
  const submit = async (p: PackageView) => {
    if (!p.manifest) return;
    setWorking(p.id);
    try {
      const { open: pick } = await import("@tauri-apps/plugin-dialog");
      const dir = await pick({ directory: true, title: "Folder to save the package in for uploading" });
      if (typeof dir === "string") {
        const where = await community.exportTo(p.id, p.state.active, dir);
        c.setMessage({ tone: "info", text: `Saved to ${where}. On GitHub's upload page, drag in the files from that folder: GitHub forks the repository and opens a pull request for you.` });
        open(`${REPO_URL}/upload/main/packages/${categoryOf(p)}/${p.id}`);
      }
    } catch (e) { c.setMessage({ tone: "warn", text: `Not exported: ${e}` }); }
    setWorking(null);
  };
  return (
    <>
      <div className="cm-head">
        <div><h2>My contributions</h2><p className="muted small">Packages you are developing on this computer, and your submissions on GitHub. Submitting is always your own action, signed in on GitHub itself; Peripheral Studio never asks for your password or a token.</p></div>
        <div className="cm-actions"><Button onClick={() => open(`${REPO_URL}/pulls?q=is%3Apr+author%3A%40me`)}><span className="cm-inline">My pull requests <External size={12} /></span></Button></div>
      </div>
      {!c.backend ? <Empty title="Packages in development">The Peripheral Studio app keeps your development packages.</Empty>
        : dev.length ? dev.map((p) => (
          <div key={p.id} className={`cm-installed${p.active ? "" : " off"}`}>
            <div className="cm-installed-main">
              <div className="cm-card-title"><span>{p.manifest?.name ?? p.id}</span><span className="badge">Development</span></div>
              <div className="muted small">{p.id} · v{p.state.active}</div>
              {p.problem && <div className="cm-problem small">{p.problem}</div>}
            </div>
            <div className="cm-installed-actions">
              <Button primary disabled={!!working || !p.manifest || !!p.problem} onClick={() => submit(p)}>{working === p.id ? "Preparing…" : "Submit"}</Button>
            </div>
          </div>
        )) : <Empty title="No packages in development">Make one with <a onClick={() => onTab("create")}>Create</a>, then import its folder on the <a onClick={() => onTab("developer")}>Developer</a> page to try it and submit it.</Empty>}
    </>
  );
}

// ---- Developer -----------------------------------------------------------------------------------

const PLAYGROUND = "// Try PSFX here. x, y: position 0..1; t: seconds.\nlet band = wave(x * 2 - t * 0.3);\ncolor = hsv(x * 0.6 + t * 0.05, 1, 0.3 + 0.7 * band);\n";

function Developer() {
  const c = useCommunity();
  const [report, setReport] = useState<{ ok: boolean; lines: string[] } | null>(null);
  const [src, setSrc] = useState(PLAYGROUND);
  const [devMode, setDevMode] = useState(() => localStorage.getItem("ps.community.devmode") === "1");
  const noParams = useMemo(() => ({}), []);
  const pickFolder = async () => {
    const { open: pick } = await import("@tauri-apps/plugin-dialog");
    const dir = await pick({ directory: true, title: "Package folder (the one with extension.json)" });
    return typeof dir === "string" ? dir : null;
  };
  const validate = async () => {
    const dir = await pickFolder();
    if (!dir) return;
    try {
      const files = await community.readFolder(dir);
      const r = await community.check(files);
      const parts = Object.entries(r.summary).filter(([, v]) => Array.isArray(v) && v.length).map(([k, v]) => `${k}: ${(v as string[]).join(", ")}`);
      setReport({ ok: true, lines: [`${r.manifest.name} ${r.manifest.version} (${r.manifest.id}) is valid.`, ...parts] });
    } catch (e) {
      const err = e as { problems?: string[]; message?: string };
      setReport({ ok: false, lines: err?.problems ?? [err?.message ?? String(e)] });
    }
  };
  const importDev = async () => { const dir = await pickFolder(); if (dir) await c.importFolder(dir); };
  return (
    <>
      <div className="cm-head"><div><h2>Developer</h2><p className="muted small">Tools for making packages. Packages imported here are labelled <strong>Development</strong> everywhere.</p></div></div>
      <div className="cm-detail-grid">
        <Card title="Local packages">
          <Toggle checked={devMode} onChange={(on) => { localStorage.setItem("ps.community.devmode", on ? "1" : "0"); setDevMode(on); }} label="Developer mode" />
          <p className="muted small">Shows the package tools and the effect playground. Nothing else changes.</p>
          {devMode && <>
            <div className="cm-actions">
              <Button onClick={validate} disabled={!c.backend}>Validate a folder</Button>
              <Button primary onClick={importDev} disabled={!c.backend}>Import local package</Button>
            </div>
            {report && <div className={`notice${report.ok ? "" : " warn"} small`}>{report.lines.map((l, i) => <div key={i}>{report.ok ? "" : "✗ "}{l}</div>)}</div>}
            <p className="muted small">Validation runs the same checks as installing and as the community repository's pull-request check. Native drivers and integrations cannot be loaded from packages in this version.</p>
          </>}
        </Card>
        <Card title="Resources">
          <div className="cm-links">
            <a onClick={() => open(docUrl("community-kit/README.md"))}>Community kit <External size={12} /></a>
            <a onClick={() => open(docUrl("community-kit/docs/effects.md"))}>PSFX effect language <External size={12} /></a>
            <a onClick={() => open(docUrl("community-kit/schemas/manifest.schema.json"))}>Package schemas <External size={12} /></a>
            <a onClick={() => open(docUrl("community-kit/docs/security.md"))}>Security model <External size={12} /></a>
            <a onClick={() => open(REPO_URL)}>Community repository <External size={12} /></a>
            <a onClick={() => open(`${MAIN_REPO}/blob/alpha/CONTRIBUTING.md`)}>Contributing to the app <External size={12} /></a>
          </div>
          {c.overview && <p className="muted small">Packages are stored in <span className="mono">{c.overview.root}</span>.</p>}
        </Card>
      </div>
      {devMode && (
        <Card title="Effect playground">
          <EffectPreview source={src} params={noParams} height={190} />
          <textarea className="text cm-code" spellCheck={false} value={src} onChange={(e) => setSrc(e.target.value)} aria-label="PSFX source" />
          <p className="muted small">The same language and limits as installed effects. Copy it into effect.psfx in your package.</p>
        </Card>
      )}
    </>
  );
}
