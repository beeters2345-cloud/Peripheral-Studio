// CUSTOMIZE for mice: pick a button on the drawing or in the list, pick what it does, Apply.
// Nothing reaches the mouse before Apply. Assignments are made in the mouse itself; only buttons
// that open programs need Peripheral Studio to run, and they say so.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Card, Notice } from "../components/Blocks";
import { Button, Field, PillSwitch, Segmented, Select, Toggle } from "../components/Controls";
import { Progress } from "../components/Activity";
import { More, Search } from "../components/Icons";
import { Popover, usePopover } from "../components/Popover";
import type { DeviceInfo } from "../types";
import { actionText, catalogue, categoryOf, KEYS, keyText, MOD_CODES, sameAction, type Option } from "./actions";
import { buttons, EVIDENCE, usePeripheral, type Action, type ButtonProfile, type Control, type Layer, type Panel } from "./api";
import { MouseMap } from "./MouseMap";

const message = (e: unknown) => String((e as Error)?.message ?? e);
const NONE = "";
const PANELS: { id: Panel; label: string }[] = [{ id: "two", label: "2 buttons" }, { id: "six", label: "6 buttons" }, { id: "twelve", label: "12 buttons" }];

export function CustomizePage({ device }: { device: DeviceInfo }) {
  const { state: st, error: loadError } = usePeripheral(device.id, device.connection);
  const [draft, setDraft] = useState<ButtonProfile | null>(null);
  const [layer, setLayer] = useState<Layer>("standard");
  const [selected, setSelected] = useState<number | null>(null);
  const [hovered, setHovered] = useState<number | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [note, setNote] = useState<{ text: string; warn?: boolean } | null>(null);

  const run = useCallback(async (label: string, f: () => Promise<unknown>) => {
    setBusy(label);
    setNote(null);
    try { await f(); return true; } catch (e) { setNote({ text: message(e), warn: true }); return false; } finally { setBusy(null); }
  }, []);

  const ready = !!st && !st.blocked;
  // What the mouse does now, once per connection. Reading changes nothing.
  const read = useRef("");
  useEffect(() => {
    const k = `${device.id}/${device.connection}`;
    if (!ready || st.base_read || read.current === k) return;
    read.current = k;
    void run("Reading the assignments from the mouse", () => buttons.read(device.id));
  }, [ready, st?.base_read, device.id, device.connection, run]);
  // Plates are swapped at any time; the mouse is asked while this page is visible.
  useEffect(() => {
    if (!ready || !st.panels) return;
    const ask = () => { if (document.visibilityState === "visible") buttons.plate(device.id).catch(() => {}); };
    const t = window.setInterval(ask, 4000);
    return () => window.clearInterval(t);
  }, [ready, st?.panels, device.id]);

  const active = st?.profiles.find((p) => p.id === st.active) ?? null;
  const profile = draft ?? active;
  const dirty = !!draft;
  const panel = st?.panels ? st.panel_chosen ?? st.panel_detected ?? "twelve" : null;
  const controls = useMemo(() => (st?.controls ?? []).filter((c) => !c.panel || c.panel === panel), [st?.controls, panel]);
  const control = controls.find((c) => c.id === selected) ?? null;

  if (!st) return <div className="stack">{loadError ? <Notice tone="warn"><span>{loadError}</span></Notice> : <Progress label="Loading the assignments" />}</div>;

  const mine = (c: Control) => profile?.layers[layer]?.[c.id] ?? null;
  const base = (c: Control) => st.base[layer]?.[c.id] ?? c.factory;
  const does = (c: Control) => { const a = mine(c); return a?.type === "default" ? c.factory : a ?? base(c); };
  // An assignment this app has no name for can still be the factory one (wheel tilt on some mice).
  const own = (c: Control) => { const a = does(c); return a?.type === "raw" && sameAction(a, c.factory) ? ({ type: "default" } as Action) : a; };
  const text = (c: Control) => actionText(own(c));
  const changed = new Set(controls.filter((c) => mine(c)).map((c) => c.id));

  const assign = (c: Control, a: Action | null) => {
    const from: ButtonProfile = profile ?? { id: "", name: `Profile ${st.profiles.length + 1}`, layers: {}, apps: [] };
    const layers = { ...from.layers, [layer]: { ...from.layers[layer] } };
    if (a) layers[layer]![c.id] = a; else delete layers[layer]![c.id];
    setNote(null);
    setDraft({ ...from, layers });
  };

  const apply = () => run(ready ? "Applying to the mouse" : "Saving", async () => {
    if (!draft) return;
    const p = await buttons.save(device.id, draft);
    setDraft(null);
    const r = await buttons.activate(device.id, p.id);
    if (r.cautions.length && !r.trial) setNote({ text: r.cautions.map((c) => c.text).join(" ") });
    else if (!r.report) setNote({ text: "Saved. It is applied as soon as the mouse is connected with the cable or its receiver." });
    else if (!r.trial) setNote({ text: r.report.written ? `Applied. The mouse confirmed ${r.report.written} change${r.report.written === 1 ? "" : "s"}.` : "The mouse already had these assignments." });
  });

  const ev = EVIDENCE[st.evidence === "unsupported" ? st.best : st.evidence];
  return (
    <div className="stack wide mmpage">
      {st.trial && <TrialDialog key={st.trial.profile} seconds={st.trial.seconds} onKeep={() => run("Keeping the assignments", () => buttons.keep(device.id))} onBack={() => run("Going back", () => buttons.revert(device.id))} />}
      {st.blocked && st.evidence === "experimental" && !st.experimental ? (
        <Notice tone="warn">
          <span><strong>Experimental.</strong> {st.note || ev.text} The first change saves the mouse's own assignments, every write is checked, and unplugging the mouse undoes it.</span>
          <Button onClick={() => run("Saving", () => buttons.experimental(st.model, true))}>Allow for this model</Button>
        </Notice>
      ) : st.blocked && <Notice tone={st.evidence === "unsupported" ? "info" : "warn"}><span>{st.blocked}</span></Notice>}
      {(st.error || note) && <Notice tone={st.error || note?.warn ? "warn" : "info"}><span role="status">{note?.text ?? st.error}</span></Notice>}

      <div className="mm-bar">
        <ProfilePicker device={device} st={st} dirty={dirty} draft={draft} busy={!!busy} onPick={(id) => run("Switching profile", () => buttons.activate(device.id, id))}
          onEdit={setDraft} onRun={run} onNote={setNote} />
        <div className="spacer" />
        {busy ? <span className="mm-busy"><Progress label={busy} />{busy}</span> : dirty && <span className="mm-unsaved">Unsaved changes</span>}
        <Button disabled={!dirty || !!busy} onClick={() => { setDraft(null); setNote(null); }}>Discard</Button>
        <Button primary disabled={!dirty || !!busy} onClick={() => void apply()}>{ready ? "Apply" : "Save"}</Button>
      </div>

      <div className="mm-grid">
        <Card className="mm-card">
          <div className="row between">
            <Segmented value={layer} onChange={setLayer} items={[{ id: "standard", label: "Standard" }, { id: "secondary", label: "Second layer", title: "Used while a button assigned to the second layer is held" }]} />
            <span className="badge tooltip" data-tip={ev.text}>{ev.label}</span>
          </div>
          <MouseMap device={device} controls={controls} panel={panel} selected={selected} hovered={hovered} changed={changed} text={text} onSelect={setSelected} onHover={setHovered} />
          {st.panels && (
            <Field label="Side plate buttons" hint={st.panel_chosen ? (st.panel_detected && st.panel_detected !== st.panel_chosen ? `The mouse reports the ${PANELS.find((p) => p.id === st.panel_detected)?.label.replace(" buttons", "-button")} plate.` : "Chosen by you.") : st.panel_detected ? "Reported by the mouse." : "The mouse did not report its plate. Choose the one you use."}>
              <PillSwitch value={st.panel_chosen ?? "auto"} onChange={(v) => void run("Saving", () => buttons.panel(device.id, v === "auto" ? null : v))}
                items={[{ id: "auto" as const, label: st.panel_detected ? `Automatic (${PANELS.find((p) => p.id === st.panel_detected)?.label.split(" ")[0]})` : "Automatic" }, ...PANELS.map((p) => ({ id: p.id, label: p.label.split(" ")[0], title: p.label }))]} />
            </Field>
          )}
        </Card>

        <Card className="mm-card">
          {control ? (
            <Editor key={`${control.id}/${layer}`} control={control} controls={st.controls} maxDpi={st.max_dpi} current={own(control)} own={mine(control)} base={base(control)} baseRead={st.base_read} onAssign={(a) => assign(control, a)} onClose={() => setSelected(null)} />
          ) : (
            <>
              <h3 className="card-title">Buttons</h3>
              <ul className="mm-list">
                {controls.map((c) => (
                  <li key={c.id}>
                    <button className={`mm-row${hovered === c.id ? " over" : ""}`} onClick={() => setSelected(c.id)} onPointerEnter={() => setHovered(c.id)} onPointerLeave={() => setHovered(null)}>
                      <span>{c.label}</span>
                      <span className={mine(c) ? "mm-set" : "muted"}>{text(c)}</span>
                      <Kind a={own(c)} />
                    </button>
                  </li>
                ))}
              </ul>
              {!st.base_read && <p className="muted small">Shown until the mouse has been read: the factory assignments, where they are known.</p>}
            </>
          )}
        </Card>
      </div>

      {profile && <AppsCard profile={profile} onChange={(apps) => setDraft({ ...profile, apps })} />}
      <Card title="Storage and recovery">
        <div className="setting-row">
          <div className="setting-text">
            <span className="flabel">Store assignments in the mouse</span>
            <span className="fnote">{st.live_only ? "No documented way to store assignments is known for this mouse." : "On: they work on other computers too, in the on-board profile that was active first. Off: the mouse forgets them when it loses power, and Peripheral Studio applies them again when it connects."}</span>
          </div>
          <Toggle checked={st.onboard} disabled={!ready || !!busy || dirty || st.live_only} onChange={(on) => void run(on ? "Storing in the mouse" : "Putting the stored assignments back", () => buttons.onboard(device.id, on))} />
        </div>
        <div className="setting-row">
          <div className="setting-text">
            <span className="flabel">Give every button back what it did before</span>
            <span className="fnote">Your profiles stay saved. The tray icon's menu has the same command, and Home › Global Shortcuts can put it on a key.</span>
          </div>
          <Button disabled={!!busy || (!st.active && !st.applied)} onClick={() => { setDraft(null); void run("Restoring the buttons", () => buttons.restore(device.id)); }}>Restore all</Button>
        </div>
      </Card>
    </div>
  );
}

/** Where an assignment runs: in the mouse, or in Peripheral Studio. */
function Kind({ a }: { a: Action | null }) {
  if (a?.type === "launch") return <span className="badge tooltip" data-tip="Peripheral Studio opens the program, so it has to be running.">Software</span>;
  if (!a || a.type === "raw") return <span className="badge unsupported tooltip" data-tip="Set by other software. It is kept as it is until you choose something else.">Kept</span>;
  return <span className="badge usable tooltip" data-tip="The mouse does this itself.">Hardware</span>;
}

function Editor({ control, controls, maxDpi, current, own, base, baseRead, onAssign, onClose }: {
  control: Control; controls: Control[]; maxDpi: number; current: Action | null; own: Action | null; base: Action | null; baseRead: boolean; onAssign: (a: Action | null) => void; onClose: () => void;
}) {
  const cats = useMemo(() => catalogue(controls), [controls]);
  const [cat, setCat] = useState(categoryOf(current));
  const [query, setQuery] = useState("");
  const q = query.trim().toLowerCase();
  const found = q ? cats.flatMap((c) => c.options.filter((o) => `${o.label} ${o.words ?? ""} ${c.label}`.toLowerCase().includes(q))).slice(0, 60) : null;
  const list = found ?? cats.find((c) => c.id === cat)?.options ?? [];
  const item = (o: Option) => (
    <button key={o.label + JSON.stringify(o.action)} role="option" aria-selected={sameAction(o.action, current)} className={`mm-opt${sameAction(o.action, current) ? " on" : ""}`} onClick={() => onAssign(o.action)}>{o.label}</button>
  );
  return (
    <div className="mm-editor">
      <div className="card-titlerow"><h3 className="card-title">{control.label}</h3><Button onClick={onClose}>All buttons</Button></div>
      <div className="mm-now"><span className="muted">Now</span><strong>{actionText(current)}</strong><Kind a={current} /></div>
      <div className="row wrap">
        <Button disabled={!own} onClick={() => onAssign(null)} title={`${baseRead ? "What the mouse had" : "Factory assignment"}: ${actionText(base)}`}>Reset this button</Button>
        {control.factory && <Button disabled={sameAction(own, { type: "default" })} onClick={() => onAssign({ type: "default" })} title={actionText(control.factory)}>Factory assignment</Button>}
      </div>
      <label className="mm-search"><Search size={15} color="var(--text-3)" /><input className="text" placeholder="Search assignments" aria-label="Search assignments" value={query} onChange={(e) => setQuery(e.target.value)} /></label>
      {!found && (
        <div className="mm-cats" role="tablist">
          {cats.map((c) => <button key={c.id} role="tab" aria-selected={c.id === cat} className={c.id === cat ? "on" : ""} onClick={() => setCat(c.id)}>{c.label}</button>)}
        </div>
      )}
      {!found && cat === "keyboard" && <KeyCapture current={current} onAssign={onAssign} />}
      {!found && cat === "dpi" && <Clutch current={current} max={maxDpi} onAssign={onAssign} />}
      {!found && cat === "program" && <Program current={current} onAssign={onAssign} />}
      {!found && cat === "layer" && <p className="muted small">While you hold this button, the others do what the second layer says.</p>}
      {!found && cat === "profile" && <p className="muted small">These switch the profiles stored in the mouse, not the ones saved here.</p>}
      {list.length > 0 ? <div className="mm-opts" role="listbox" aria-label="Assignments">{list.map(item)}</div> : found && <p className="muted small">Nothing matches.</p>}
    </div>
  );
}

function KeyCapture({ current, onAssign }: { current: Action | null; onAssign: (a: Action) => void }) {
  const [on, setOn] = useState(false);
  const [held, setHeld] = useState(0);
  const mods = useRef(0);
  useEffect(() => {
    if (!on) return;
    mods.current = 0;
    setHeld(0);
    const stop = () => setOn(false);
    const key = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat) return;
      const bit = MOD_CODES[e.code];
      if (bit) {
        if (e.type === "keydown") { mods.current |= bit; setHeld(mods.current); }
        // Released without another key: the modifiers alone are the assignment.
        else if (mods.current) { onAssign({ type: "key", mods: mods.current, usage: 0 }); stop(); }
      } else if (e.type === "keydown" && KEYS[e.code]) { onAssign({ type: "key", mods: mods.current, usage: KEYS[e.code][0] }); stop(); }
    };
    window.addEventListener("keydown", key, true);
    window.addEventListener("keyup", key, true);
    window.addEventListener("blur", stop);
    return () => { window.removeEventListener("keydown", key, true); window.removeEventListener("keyup", key, true); window.removeEventListener("blur", stop); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [on]);
  return (
    <button className={`shortcut mm-capture${on ? " recording" : ""}`} onClick={() => setOn(!on)}>
      {on ? (held ? `${keyText(held, 0)} + …` : "Press a key or a combination") : current?.type === "key" ? keyText(current.mods, current.usage) : "Record a key or a combination"}
    </button>
  );
}

function Clutch({ current, max, onAssign }: { current: Action | null; max: number; onAssign: (a: Action) => void }) {
  const [v, setV] = useState(String(current?.type === "dpi" && current.dpi ? current.dpi : 400));
  const n = Math.round(Number(v));
  const ok = n >= 100 && n <= max;
  return (
    <Field label="Sensitivity while held" hint={`100 to ${max} DPI`}>
      <div className="row"><input className="text mm-num-in" inputMode="numeric" aria-label="DPI" value={v} onChange={(e) => setV(e.target.value)} /><Button disabled={!ok} onClick={() => onAssign({ type: "dpi", op: "clutch", dpi: n })}>Use</Button></div>
    </Field>
  );
}

function Program({ current, onAssign }: { current: Action | null; onAssign: (a: Action) => void }) {
  const [args, setArgs] = useState(current?.type === "launch" ? current.args : "");
  const path = current?.type === "launch" ? current.path : null;
  const pick = async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const f = await open({ multiple: false, title: "Choose a program or file" });
    if (typeof f === "string") onAssign({ type: "launch", path: f, args });
  };
  return (
    <>
      <p className="muted small">Peripheral Studio opens it, so it has to be running (the tray is enough). Up to 12 per profile.</p>
      <div className="row"><Button onClick={() => void pick()}>{path ? "Choose another" : "Choose a program"}</Button>{path && <span className="ellipsis" title={path}>{path}</span>}</div>
      {path && <Field label="Options for the program"><input className="text" value={args} onChange={(e) => setArgs(e.target.value)} onBlur={() => args !== (current as { args: string }).args && onAssign({ type: "launch", path, args })} /></Field>}
    </>
  );
}

function ProfilePicker({ device, st, dirty, draft, busy, onPick, onEdit, onRun, onNote }: {
  device: DeviceInfo; st: NonNullable<ReturnType<typeof usePeripheral>["state"]>; dirty: boolean; draft: ButtonProfile | null; busy: boolean; onPick: (id: string | null) => void;
  onEdit: (p: ButtonProfile) => void; onRun: (label: string, f: () => Promise<unknown>) => Promise<boolean>; onNote: (n: { text: string; warn?: boolean }) => void;
}) {
  const menu = usePopover();
  const [naming, setNaming] = useState<string | null>(null);
  const active = st.profiles.find((p) => p.id === st.active) ?? null;
  const by = st.applied !== st.active && st.is_applied ? st.profiles.find((p) => p.id === st.applied) : null;
  const files = async (save: boolean) => {
    const d = await import("@tauri-apps/plugin-dialog");
    const filters = [{ name: "Button profile", extensions: ["json"] }];
    if (save && active) {
      const path = await d.save({ filters, defaultPath: `${active.name}.json` });
      if (path) await onRun("Exporting", () => buttons.exportTo(device.id, active.id, path));
    } else if (!save) {
      const path = await d.open({ filters, multiple: false });
      if (typeof path === "string") await onRun("Importing", async () => {
        const [p, left] = await buttons.importFrom(device.id, path);
        window.setTimeout(() => onNote({ text: `"${p.name}" was imported.${left ? ` ${left} assignment${left === 1 ? " does" : "s do"} not fit this mouse or would open a program, and ${left === 1 ? "was" : "were"} left out.` : ""} Choose it to use it.` }));
      });
    }
  };
  const item = (label: string, f: () => void, disabled = false) => <button className="menu-item" role="menuitem" disabled={disabled} onClick={() => { menu.close(); f(); }}>{label}</button>;
  if (naming !== null) {
    const save = () => { const p = draft ?? active; if (p && naming.trim()) onEdit({ ...p, name: naming.trim() }); setNaming(null); };
    return (
      <form className="row" onSubmit={(e) => { e.preventDefault(); save(); }}>
        <input className="text" autoFocus maxLength={60} aria-label="Profile name" value={naming} onChange={(e) => setNaming(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") setNaming(null); }} />
        <Button onClick={save}>Rename</Button>
      </form>
    );
  }
  return (
    <div className="row">
      {dirty ? <span className="mm-name">{draft!.name}</span> : (
        <Select label="Button profile" width={240} value={st.active ?? NONE} disabled={busy} onChange={(v) => onPick(v || null)}
          options={[{ value: NONE, label: "The mouse's own assignments" }, ...st.profiles.map((p) => ({ value: p.id, label: p.name }))]} />
      )}
      <button ref={menu.ref} className="iconbtn" aria-label="Profile actions" aria-haspopup="menu" aria-expanded={menu.open} disabled={busy} onClick={() => menu.setOpen(!menu.open)}><More /></button>
      {menu.open && (
        <Popover anchor={menu.ref} onClose={menu.close} role="menu" label="Profile actions">
          {item("New profile", () => onEdit({ id: "", name: `Profile ${st.profiles.length + 1}`, layers: {}, apps: [] }), dirty)}
          {item("Rename", () => setNaming((draft ?? active)!.name), !draft && !active)}
          {item("Duplicate", () => void onRun("Duplicating", () => buttons.duplicate(device.id, active!.id)), !active || dirty)}
          {item("Export", () => void files(true), !active || dirty)}
          {item("Import", () => void files(false), dirty)}
          {item("Delete", () => void onRun("Deleting", () => buttons.remove(device.id, active!.id)), !active || dirty)}
        </Popover>
      )}
      {by && <span className="muted small">In use now: {by.name}</span>}
    </div>
  );
}

function AppsCard({ profile, onChange }: { profile: ButtonProfile; onChange: (apps: string[]) => void }) {
  const [name, setName] = useState("");
  const add = () => { const n = name.trim().split(/[\\/]/).pop() ?? ""; if (n && !profile.apps.some((a) => a.toLowerCase() === n.toLowerCase())) onChange([...profile.apps, n]); setName(""); };
  return (
    <Card title="Use for programs" help="Peripheral Studio looks once a second at which program is in front, only while a profile lists one. It never touches the program itself.">
      <p className="card-desc">While one of these programs is in front, the mouse uses "{profile.name}". The switch is never stored in the mouse.</p>
      <div className="row wrap">
        {profile.apps.map((a) => <span key={a} className="mm-app">{a}<button aria-label={`Remove ${a}`} onClick={() => onChange(profile.apps.filter((x) => x !== a))}>×</button></span>)}
        <form className="row" onSubmit={(e) => { e.preventDefault(); add(); }}>
          <input className="text" placeholder="program.exe" aria-label="Program file name" value={name} onChange={(e) => setName(e.target.value)} />
          <Button disabled={!name.trim()} onClick={add}>Add</Button>
        </form>
      </div>
    </Card>
  );
}

/** The left click has moved: without an answer the old assignments come back by themselves. */
function TrialDialog({ seconds, onKeep, onBack }: { seconds: number; onKeep: () => void; onBack: () => void }) {
  const [left, setLeft] = useState(Math.max(1, seconds));
  useEffect(() => { const t = window.setInterval(() => setLeft((s) => Math.max(0, s - 1)), 1000); return () => window.clearInterval(t); }, []);
  return (
    <div className="modal-back">
      <div className="modal" role="alertdialog" aria-label="Keep the new left click?" onKeyDown={(e) => { if (e.key === "Escape") onBack(); }}>
        <h3 className="card-title">Keep the new left click?</h3>
        <p className="card-desc">The left button no longer clicks. If you can press a button here, everything works. Otherwise the previous assignments return in {left} s. The keyboard works too: Tab and Enter.</p>
        <div className="modal-actions">
          <button className="btn" autoFocus onClick={onBack}>Go back</button>
          <Button primary onClick={onKeep}>Keep</Button>
        </div>
      </div>
    </div>
  );
}
