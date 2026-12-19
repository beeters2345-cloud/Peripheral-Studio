// The update experience, inside the existing window: a quiet indicator in the navigation bar,
// one "Update ready" notice (never a full-screen page, never stealing focus), the one-time
// "updated" notice after a successful update, the changelog and Settings → Updates.
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { Card } from "../components/Blocks";
import { Button, Segmented, Toggle } from "../components/Controls";
import { Progress } from "../components/Activity";
import { Refresh } from "../components/Icons";
import { ago, clock, KIND_LABEL, mb, transfer, updates, useUpdateStatus, type Channel, type Prefs, type Snapshot, type Status, type Track, type Updated } from "./api";

interface Ctx { snap: Snapshot | null; set: (s: Snapshot | null) => void; openNotes: (v?: string) => void }
const UpdatesContext = createContext<Ctx>({ snap: null, set: () => {}, openNotes: () => {} });
export const useUpdates = () => useContext(UpdatesContext);

/** Ticks only while something time-based is on screen. */
function useNow(active: boolean, ms = 500) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    setNow(Date.now());
    const id = window.setInterval(() => document.visibilityState === "visible" && setNow(Date.now()), ms);
    return () => window.clearInterval(id);
  }, [active, ms]);
  return now;
}

const busy = (s?: Status | null) => !!s && ["checking", "downloading", "verifying", "installing"].includes(s.phase);

/** One line of truthful progress: operation, figures when known, elapsed time. */
export function UpdateProgress({ s }: { s: Status }) {
  const now = useNow(busy(s));
  const t = transfer(s, now);
  let what = "";
  let figures: string[] = [];
  if (s.phase === "checking") what = "Checking for updates";
  else if (s.phase === "verifying") what = "Verifying update signature";
  else if (s.phase === "installing") what = "Preparing installation";
  else if (s.phase === "downloading") {
    what = `Downloading Peripheral Studio v${s.version}`;
    if (s.total) figures.push(`${t.pct}% · ${mb(s.received)} of ${mb(s.total)}`);
    else if (s.received) figures.push(`${mb(s.received)} received`);
    if (t.speed) figures.push(`${(t.speed / 1e6).toFixed(1)} MB/s`);
    if (t.left != null && t.left > 1) figures.push(`about ${clock(t.left * 1000)} left`);
  }
  figures = [...figures, `Elapsed time ${clock(t.elapsed)}`];
  return (
    <div className="upd-progress">
      <div className="startup-status"><span>{what}</span><span className="muted">{figures.join(" · ")}</span></div>
      <Progress done={s.phase === "downloading" && s.total ? s.received : undefined} total={s.phase === "downloading" && s.total ? s.total : undefined} label={what} />
    </div>
  );
}

// ---- release notes ---------------------------------------------------------------------------

/** Renders the changelog's Markdown subset (headings, bullets, paragraphs, **bold**, `code`). */
export function Notes({ text }: { text: string }) {
  const inline = (l: string) =>
    l.split(/(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\([^)]+\))/g).map((p, i) =>
      p.startsWith("**") ? <strong key={i}>{p.slice(2, -2)}</strong>
        : p.startsWith("`") ? <code key={i}>{p.slice(1, -1)}</code>
        : p.startsWith("[") ? <span key={i}>{p.slice(1, p.indexOf("]"))}</span>
        : p,
    );
  const blocks: ReactNode[] = [];
  let list: string[] = [];
  const flush = () => {
    if (list.length) blocks.push(<ul key={blocks.length}>{list.map((l, i) => <li key={i}>{inline(l)}</li>)}</ul>);
    list = [];
  };
  for (const raw of text.split(/\r?\n/)) {
    const l = raw.trimEnd();
    if (/^\s*[-*] /.test(l)) { list.push(l.replace(/^\s*[-*] /, "")); continue; }
    flush();
    if (!l.trim()) continue;
    const h = /^(#{1,4}) (.*)$/.exec(l);
    if (h) blocks.push(h[1].length <= 2 ? <h3 key={blocks.length}>{h[2].replace(/\[|\]/g, "")}</h3> : <h4 key={blocks.length}>{h[2]}</h4>);
    else blocks.push(<p key={blocks.length}>{inline(l)}</p>);
  }
  flush();
  return <div className="notes">{blocks}</div>;
}

function ChangelogModal({ version, onClose }: { version?: string; onClose: () => void }) {
  const { snap } = useUpdates();
  const [full, setFull] = useState<string | null>(null);
  useEffect(() => { updates.changelog().then(setFull).catch(() => setFull(null)); }, []);
  // A new version's notes come from its signed release feed; the installed history from CHANGELOG.md.
  const staged = version && (snap?.status.version === version ? snap.status.notes : snap?.stored.latest === version ? snap.stored.latest_notes : null);
  const body = staged || (full ? full.replace(/^# Changelog[\s\S]*?(?=\n## )/, "").trim() : null);
  useEffect(() => {
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [onClose]);
  return (
    <div className="modal-back" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal upd-notes" role="dialog" aria-label="Release notes">
        <div className="card-title">{version && staged ? `What's new in ${version}` : "Changelog"}</div>
        <div className="upd-notes-body">{body ? <Notes text={body} /> : <p className="muted small">No release notes are available.</p>}</div>
        <div className="modal-actions">
          {snap?.release_page && <Button onClick={() => updates.open(snap.release_page)}>All releases on GitHub</Button>}
          <Button primary onClick={onClose}>Close</Button>
        </div>
      </div>
    </div>
  );
}

// ---- provider: indicator state, "Update ready", "updated" ------------------------------------

export function UpdatesProvider({ ready, children }: { ready: boolean; children: ReactNode }) {
  const [snap, set] = useUpdateStatus();
  const [notesFor, setNotesFor] = useState<string | undefined | null>(null);
  const [updated, setUpdated] = useState<Updated | null>(null);
  const [hidden, setHidden] = useState<string | null>(null);

  // After start-up has really finished, confirm a pending update (once).
  useEffect(() => {
    if (!ready) return;
    updates.startupOk().then((u) => {
      if (u) {
        setUpdated(u);
        updates.ack();
      }
    }).catch(() => {});
  }, [ready]);

  const ctx = useMemo<Ctx>(() => ({ snap, set, openNotes: (v) => setNotesFor(v) }), [snap, set]);
  const s = snap?.status;
  const readyVersion = s?.phase === "ready" ? s.version : null;
  const showReady = !!readyVersion && snap?.stored.prefs.notify_ready !== false && snap?.stored.dismissed !== readyVersion && hidden !== readyVersion && snap?.kind !== "portable";
  const showNotes = snap?.stored.prefs.show_notes !== false;
  // Former Beta users, once, after start-up (and not on top of the "updated" notice).
  const [betaLater, setBetaLater] = useState(false);
  const showBeta = ready && !updated && !betaLater && !!snap?.stored.beta_notice && snap.stored.prefs.channel === "latest";
  return (
    <UpdatesContext.Provider value={ctx}>
      {children}
      {showReady && <ReadyToast version={readyVersion!} onLater={() => { setHidden(readyVersion); updates.later(); }} onNotes={() => setNotesFor(readyVersion!)} />}
      {updated && (showNotes
        ? <UpdatedNotice u={updated} onClose={() => setUpdated(null)} onFull={() => { setUpdated(null); setNotesFor(undefined); }} />
        : <UpdatedToast u={updated} onClose={() => setUpdated(null)} onNotes={() => { setUpdated(null); setNotesFor(updated.to); }} />)}
      {notesFor !== null && <ChangelogModal version={notesFor} onClose={() => setNotesFor(null)} />}
      {showBeta && (
        <div className="modal-back">
          <div className="modal" role="dialog" aria-label="Release channels have changed">
            <div className="card-title">Release channels have changed</div>
            <BetaNoticeText />
            <div className="modal-actions">
              <Button onClick={() => setBetaLater(true)}>Decide Later</Button>
              <Button onClick={() => updates.betaNotice(true).then(set)}>Use Stable</Button>
              <Button primary onClick={() => updates.betaNotice(false).then(set)}>Keep Latest Release</Button>
            </div>
          </div>
        </div>
      )}
    </UpdatesContext.Provider>
  );
}

function BetaNoticeText() {
  return (
    <>
      <p className="small">The Beta channel has been replaced by <strong>Latest Release</strong>, which delivers the newest version published, including <strong>Alpha</strong> releases as well as Beta and Stable ones. Alpha releases are experimental and may be unstable.</p>
      <p className="small">Until you choose, you keep receiving Beta and Stable releases only. Choose <strong>Stable</strong> for fully tested releases. Your settings, profiles and calibration are not affected either way.</p>
    </>
  );
}

/** The same choice inside Settings › Updates while it is open. */
function BetaNotice() {
  const { set } = useUpdates();
  return (
    <div className="upd-note">
      <BetaNoticeText />
      <div className="row wrap upd-actions">
        <Button onClick={() => updates.betaNotice(true).then(set)}>Use Stable</Button>
        <Button primary onClick={() => updates.betaNotice(false).then(set)}>Keep Latest Release</Button>
      </div>
    </div>
  );
}

function ReadyToast({ version, onLater, onNotes }: { version: string; onLater: () => void; onNotes: () => void }) {
  const { snap } = useUpdates();
  const [err, setErr] = useState<string | null>(null);
  const installing = snap?.status.phase === "installing";
  const needsPrompt = snap?.kind === "deb" || snap?.kind === "rpm";
  const restart = () => { setErr(null); updates.restart().catch((e) => setErr(String(e?.message ?? e))); };
  return (
    <div className="toast upd-toast" role="status" aria-live="polite">
      <div className="upd-toast-title">Update ready</div>
      <p className="small">
        Peripheral Studio v{version} is ready. Restart the application to finish updating.
        {needsPrompt ? " Your system will ask for your password to install the package." : ""}
      </p>
      {installing && snap && <UpdateProgress s={snap.status} />}
      {err && <p className="small upd-err">{err}</p>}
      <div className="modal-actions">
        <Button onClick={onNotes}>View Changes</Button>
        <Button onClick={onLater} disabled={installing}>Later</Button>
        <Button primary onClick={restart} disabled={installing}>Restart Now</Button>
      </div>
    </div>
  );
}

function UpdatedNotice({ u, onClose, onFull }: { u: Updated; onClose: () => void; onFull: () => void }) {
  return (
    <div className="modal-back" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal upd-notes" role="dialog" aria-label="Peripheral Studio has been updated">
        <div className="card-title">Peripheral Studio has been updated</div>
        <p className="small">You're now running version {u.to}{u.from ? ` (updated from ${u.from})` : ""}.</p>
        {u.notes ? <><div className="upd-sub">What's new</div><div className="upd-notes-body"><Notes text={u.notes} /></div></> : <p className="muted small">This release has no notes.</p>}
        <div className="modal-actions">
          <Button onClick={onFull}>View Full Changelog</Button>
          <Button primary onClick={onClose}>Continue</Button>
        </div>
      </div>
    </div>
  );
}

/** The quiet form of the "updated" confirmation (release notes after updating turned off). */
function UpdatedToast({ u, onClose, onNotes }: { u: Updated; onClose: () => void; onNotes: () => void }) {
  return (
    <div className="toast upd-toast" role="status" aria-live="polite">
      <div className="upd-toast-title">Peripheral Studio has been updated</div>
      <p className="small">You're now running version {u.to}.</p>
      <div className="modal-actions">
        <Button onClick={onNotes}>What's new</Button>
        <Button primary onClick={onClose}>Dismiss</Button>
      </div>
    </div>
  );
}

/** Navigation bar indicator: only while downloading, verifying, installing or ready. */
export function UpdateIndicator({ onOpen }: { onOpen: () => void }) {
  const { snap } = useUpdates();
  const s = snap?.status;
  const now = useNow(s?.phase === "downloading");
  if (!s || !["downloading", "verifying", "installing", "ready"].includes(s.phase)) return null;
  const t = transfer(s, now);
  const label = s.phase === "ready" ? `Update ready · v${s.version}`
    : s.phase === "downloading" ? `Downloading update${t.pct != null ? ` · ${t.pct}%` : ""}`
    : s.phase === "verifying" ? "Verifying update" : "Installing update";
  return (
    <button className={`upd-chip${s.phase === "ready" ? " ready" : ""}`} onClick={onOpen} title="Open Settings › Updates">
      {s.phase !== "ready" && <span className="spinner" aria-hidden />}
      <span>{label}</span>
    </button>
  );
}

// ---- Settings → Updates ----------------------------------------------------------------------

const CHANNELS: { id: Channel; label: string; title: string }[] = [
  { id: "stable", label: "Stable", title: "Receive fully tested, stable releases recommended for everyday use." },
  { id: "latest", label: "Latest Release", title: "Receive the newest available version, including Alpha, Beta and Stable releases." },
];

const CHANNEL_NOTE: Record<Channel, string> = {
  stable: "Receive fully tested, stable releases recommended for everyday use.",
  latest: "Receive the newest available version, including Alpha, Beta and Stable releases.",
};

const TRACK_LABEL: Record<Track, string> = { stable: "Stable", beta: "Beta", alpha: "Alpha" };

/** The release line a version is published on: 0.4.0-alpha.1 → alpha, 0.3.0-beta.2 → beta, 0.3.0 → stable. */
export function trackOf(version: string): Track {
  return /-alpha\b/i.test(version) ? "alpha" : /-(beta|rc)\b/i.test(version) ? "beta" : version.includes("-") ? "alpha" : "stable";
}

export function UpdatesSettings() {
  const { snap, set, openNotes } = useUpdates();
  const [err, setErr] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<Channel | null>(null);
  // After choosing Stable on a pre-release build: the older Stable version on offer, if any.
  const [stableOffer, setStableOffer] = useState<{ version: string | null; asked: boolean; installing: boolean; error: string | null } | null>(null);
  if (!snap) {
    return <div className="stack"><Card title="Updates"><p className="card-desc">Updates are managed by the desktop app. This preview has no update service.</p></Card></div>;
  }
  const { stored, status: s } = snap;
  const p = stored.prefs;
  const save = (next: Partial<Prefs>) => updates.setPrefs({ ...p, ...next }).then(set).catch((e) => setErr(String(e?.message ?? e)));
  const check = () => { setErr(null); updates.check().then(set).catch((e) => setErr(String(e?.message ?? e))); };
  const restart = () => { setErr(null); updates.restart().catch((e) => setErr(String(e?.message ?? e))); };
  const dev = snap.kind === "development";
  const selfInstalls = ["installer", "appimage", "macapp", "deb", "rpm"].includes(snap.kind);
  const latest = stored.latest ?? (s.phase === "up_to_date" ? snap.current : null);

  let state = "Not checked yet.";
  if (dev) state = "Development build: update checks are off.";
  else if (s.phase === "checking" || s.phase === "downloading" || s.phase === "verifying" || s.phase === "installing") state = "";
  else if (s.phase === "up_to_date") state = s.message ?? "Peripheral Studio is up to date.";
  else if (s.phase === "available") state = selfInstalls
    ? `Version ${s.version} is available.${p.auto_download ? "" : " Automatic download is off."}`
    : `Version ${s.version} is available. ${snap.kind === "portable" ? "Portable copies never change themselves: install PeripheralStudio-Setup.exe from the Releases page to get automatic updates." : ""}`;
  else if (s.phase === "ready") state = `Version ${s.version} is downloaded, verified and ready. Restart to finish updating${p.install_on_quit && (snap.kind === "installer" || snap.kind === "appimage" || snap.kind === "macapp") ? ", or it installs when you quit from the tray" : ""}.`;
  else if (s.phase === "error") state = s.error ?? "The last update attempt failed.";
  const offline = s.phase === "error" && /No connection|Could not reach/.test(s.error ?? "");
  const last = stored.history[0];
  const justInstalled = !busy(s) && s.phase !== "error" && s.phase !== "ready" && last?.outcome === "installed" && last.to === snap.current && Date.now() / 1000 - last.at < 86400;
  const heading = dev ? null
    : s.phase === "checking" ? "Checking for updates"
    : s.phase === "downloading" ? "Downloading update"
    : s.phase === "verifying" ? "Verifying update"
    : s.phase === "installing" ? "Preparing installation"
    : s.phase === "ready" ? "Ready to restart"
    : s.phase === "available" ? "Update available"
    : offline ? "Internet unavailable"
    : s.phase === "error" ? "Update failed"
    : justInstalled ? "Installation successful"
    : s.phase === "up_to_date" ? "You're up to date"
    : null;

  return (
    <div className="stack">
      <Card title="Updates" extra={
        <div className="row">
          <button className="iconbtn" aria-label="Check again now" title="Check again now (asks GitHub, not a cached answer)" onClick={check} disabled={dev || busy(s)}>
            <Refresh className={s.phase === "checking" ? "spin" : undefined} />
          </button>
          <Button onClick={check} disabled={dev || busy(s)}>Check for Updates</Button>
        </div>
      }>
        <dl className="kv">
          <dt>Installed version</dt><dd>{snap.current}{trackOf(snap.current) !== "stable" && <> <span className="badge" title={`A${trackOf(snap.current) === "alpha" ? "n alpha" : " beta"} release`}>{TRACK_LABEL[trackOf(snap.current)]}</span></>}</dd>
          <dt>Latest available</dt><dd>{latest ?? "Unknown until the first check"}</dd>
          <dt>Platform</dt><dd>{snap.platform === "windows" ? "Windows" : snap.platform === "linux" ? "Linux (beta)" : snap.platform} · {snap.arch}</dd>
          <dt>Installation</dt><dd>{KIND_LABEL[snap.kind]}</dd>
          <dt>Release channel</dt><dd>{CHANNELS.find((c) => c.id === p.channel)?.label ?? "Stable"}</dd>
          <dt>Last successful check</dt><dd>{ago(stored.last_success)}</dd>
        </dl>
        <div className="upd-state">
          {heading && <div className="upd-sub">{heading}</div>}
          {justInstalled && <p className="small">Updated from {last.from} to {last.to} {ago(last.at).toLowerCase()}.</p>}
          {busy(s) ? <UpdateProgress s={s} /> : <p className={`small${s.phase === "error" ? " upd-err" : ""}`}>{state}</p>}
          {s.phase === "error" && s.retry_at && <p className="muted small">Next automatic attempt {new Date(s.retry_at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}.</p>}
          {err && <p className="small upd-err">{err}</p>}
          <div className="row wrap upd-actions">
            {s.phase === "ready" && selfInstalls && <Button primary onClick={restart}>Restart to Update</Button>}
            {s.phase === "available" && selfInstalls && !p.auto_download && <Button onClick={check}>Download Now</Button>}
            {s.phase === "error" && <Button onClick={check}>Retry</Button>}
            {(s.version || stored.latest) && <Button onClick={() => openNotes(s.version ?? stored.latest ?? undefined)}>View Release Notes</Button>}
            <Button onClick={() => openNotes(undefined)}>Changelog</Button>
            {snap.kind === "portable" && s.phase === "available" && <Button primary onClick={() => updates.open(`${snap.release_page}/latest`)}>Open Releases Page</Button>}
          </div>
        </div>
      </Card>

      <Card title="Automatic updates">
        <div className="setting-row">
          <div className="setting-text"><span className="flabel">Check automatically</span><span className="fnote">Shortly after start-up and every six hours, in the background. Only GitHub is contacted, and no personal data is sent.</span></div>
          <Toggle checked={p.auto_check} disabled={dev} onChange={(v) => save({ auto_check: v })} />
        </div>
        <div className="setting-row">
          <div className="setting-text"><span className="flabel">Download automatically</span><span className="fnote">{selfInstalls ? "Downloads and verifies new versions at low priority. Nothing is installed until you restart or quit." : "Not available for this installation type."}</span></div>
          <Toggle checked={p.auto_download && selfInstalls} disabled={dev || !selfInstalls} onChange={(v) => save({ auto_download: v })} />
        </div>
        {(snap.kind === "installer" || snap.kind === "appimage" || snap.kind === "macapp") && (
          <div className="setting-row">
            <div className="setting-text"><span className="flabel">Finish updating when I quit</span><span className="fnote">After you choose Later, a ready update installs when you quit from the tray menu.</span></div>
            <Toggle checked={p.install_on_quit} disabled={dev} onChange={(v) => save({ install_on_quit: v })} />
          </div>
        )}
        <div className="setting-row">
          <div className="setting-text">
            <span className="flabel">Release channel</span>
            <span className="fnote">{CHANNEL_NOTE[p.channel]}</span>
          </div>
          <Segmented items={CHANNELS} value={p.channel} onChange={(c) => {
            if (c === p.channel) return;
            if (c === "latest") { setConfirm("latest"); return; }
            save({ channel: "stable" }).then(() => {
              if (trackOf(snap.current) === "stable" || dev) return;
              // A pre-release build may be ahead of Stable: offer the Stable version, never install it silently.
              setStableOffer({ version: null, asked: false, installing: false, error: null });
              updates.stableOffer().then((v) => setStableOffer(v ? { version: v, asked: true, installing: false, error: null } : null))
                .catch((e) => setStableOffer({ version: null, asked: false, installing: false, error: String(e?.message ?? e) }));
            });
          }} />
        </div>
        {stored.beta_notice && p.channel === "latest" && <BetaNotice />}
        {p.channel === "stable" && trackOf(snap.current) !== "stable" && (
          <p className="small upd-note">
            You are running {snap.current}, a{trackOf(snap.current) === "alpha" ? "n alpha" : " beta"} release. Peripheral Studio never
            downgrades by itself: you stay on this version until a newer Stable release is published
            {selfInstalls ? <>, or you install the latest Stable version now.{" "}
              <button className="link" disabled={!!stableOffer && !stableOffer.error && !stableOffer.asked} onClick={() => {
                setStableOffer({ version: null, asked: false, installing: false, error: null });
                updates.stableOffer().then((v) => setStableOffer({ version: v, asked: true, installing: false, error: v ? null : "No Stable version older than this one is published, so there is nothing to go back to." }))
                  .catch((e) => setStableOffer({ version: null, asked: false, installing: false, error: String(e?.message ?? e) }));
              }}>Install the latest Stable version</button></>
              : <>. To go back now, install the Stable version from the Releases page.{" "}
              <button className="link" onClick={() => updates.open(`${snap.release_page}/latest`)}>Open the Releases page</button></>}
          </p>
        )}
        {stableOffer?.error && !stableOffer.asked && <p className="small upd-err">Could not look up the Stable version: {stableOffer.error}</p>}
        {stableOffer?.asked && !stableOffer.version && stableOffer.error && <p className="small upd-note">{stableOffer.error}</p>}
        <div className="setting-row">
          <div className="setting-text"><span className="flabel">Tell me when an update is ready</span><span className="fnote">A small notice in the window. The tray menu always offers "Restart to update" once one is ready.</span></div>
          <Toggle checked={p.notify_ready !== false} disabled={dev} onChange={(v) => save({ notify_ready: v })} />
        </div>
        <div className="setting-row">
          <div className="setting-text"><span className="flabel">Show what's new after updating</span><span className="fnote">The release notes, the first time you open the window after an update. Off: a short confirmation only.</span></div>
          <Toggle checked={p.show_notes !== false} disabled={dev} onChange={(v) => save({ show_notes: v })} />
        </div>
        {stored.paused_version && <p className="small upd-err">Automatic installs are paused because version {stored.paused_version} did not finish starting. Check for updates to try a newer version.</p>}
      </Card>

      <Card title="Update history">
        {stored.history.length === 0 ? <p className="muted small">No updates have been installed by this copy yet.</p> : (
          <ol className="upd-history">
            {stored.history.map((h, i) => (
              <li key={i}>
                <span className={h.outcome === "installed" ? "" : "upd-err"}>{h.outcome === "installed" ? "Updated" : "Failed"} {h.from} → {h.to}</span>
                <span className="muted">{new Date(h.at * 1000).toLocaleString()}</span>
                {h.detail && <span className="muted small upd-detail">{h.detail}</span>}
              </li>
            ))}
          </ol>
        )}
        <p className="muted small upd-foot">
          Restoring a previous version is not automatic: install it from the Releases page. Your settings are backed up before every
          update (in the data folder's <code>backups</code>), and newer settings are never downgraded.
        </p>
      </Card>

      {confirm === "latest" && (
        <div className="modal-back" onMouseDown={(e) => e.target === e.currentTarget && setConfirm(null)}>
          <div className="modal" role="dialog" aria-label="Switch to Latest Release">
            <div className="card-title">Receive the latest releases?</div>
            <p className="small">You will receive the newest version published, including Alpha and Beta releases. These are experimental builds: they may contain bugs, crashes, unfinished features or unstable hardware support.</p>
            <p className="small">Your settings and profiles are backed up before every update. You can return to Stable at any time; Peripheral Studio never downgrades by itself, and offers to install the latest Stable version when you switch back.</p>
            <div className="modal-actions">
              <Button onClick={() => setConfirm(null)}>Cancel</Button>
              <Button primary onClick={() => { setConfirm(null); save({ channel: "latest" }); }}>Use Latest Release</Button>
            </div>
          </div>
        </div>
      )}
      {stableOffer?.asked && stableOffer.version && (
        <div className="modal-back" onMouseDown={(e) => e.target === e.currentTarget && !stableOffer.installing && setStableOffer(null)}>
          <div className="modal" role="dialog" aria-label="Install the latest Stable version">
            <div className="card-title">Install Stable {stableOffer.version}?</div>
            <p className="small">You are running {snap.current}, which is newer than the latest Stable release. You can keep it until a newer Stable release arrives, or install Stable {stableOffer.version} now. That replaces this version with an older one.</p>
            <p className="small">Your settings, profiles, calibration and devices are backed up first and kept. Features that only exist in {snap.current} (for example community effects) are not available in {stableOffer.version}, and layers using them may need to be set up again.</p>
            {stableOffer.installing && snap.status.phase !== "error" && <UpdateProgress s={snap.status} />}
            {stableOffer.error && <p className="small upd-err">{stableOffer.error}</p>}
            <div className="modal-actions">
              <Button onClick={() => setStableOffer(null)} disabled={stableOffer.installing && !stableOffer.error}>Keep {snap.current}</Button>
              <Button primary disabled={stableOffer.installing && !stableOffer.error} onClick={() => {
                setStableOffer({ ...stableOffer, installing: true, error: null });
                updates.installStable().catch((e) => setStableOffer((o) => o && { ...o, installing: false, error: String(e?.message ?? e) }));
              }}>Install Stable {stableOffer.version}</Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
