// COLOR CALIBRATION card on the Lighting page: turn calibration on or off, pick a preset, run the
// wizard, reset. Calibration is a property of this keyboard model, not of a profile: it stays
// active when profiles or effects change. There are no built-in presets.
import { deviceNoun } from "../devices/DeviceCanvas";
import { useCallback, useEffect, useState } from "react";
import { Card } from "../components/Blocks";
import { Button, Select, Toggle } from "../components/Controls";
import { More } from "../components/Icons";
import { calApi, calibrationSupport, identityCalibration, type Calibration, type CalibrationState } from "./calibration";
import { CalibrationWizard } from "./CalibrationWizard";
import { Modal, NameDialog } from "./ProfileBar";
import { Popover, usePopover } from "../components/Popover";
import { useLighting } from "./state";
import { newId, type Hex } from "./api";

const SAMPLES: Hex[] = ["#ffffff", "#ff0000", "#00ff00", "#0000ff", "#ff8000", "#00ffff", "#ff00ff", "#808080"];

const EMPTY: CalibrationState = { enabled: false, active: null, presets: [] };

export function CalibrationCard() {
  const L = useLighting();
  const noun = deviceNoun(L.device);
  const Noun = noun[0].toUpperCase() + noun.slice(1);
  const [state, setState] = useState<CalibrationState>(EMPTY);
  const [loaded, setLoaded] = useState(false);
  const [corrected, setCorrected] = useState<Hex[]>(SAMPLES);
  const [wizard, setWizard] = useState<null | { from: Calibration; presetId: string | null }>(null);
  const [dialog, setDialog] = useState<null | "rename" | "delete">(null);
  const menu = usePopover();

  useEffect(() => {
    if (!L.backend) return;
    calApi.get(L.adapter).then((s) => { setState(s); setLoaded(true); }).catch((e) => L.setMessage({ tone: "warn", text: String(e.message ?? e) }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [L.backend, L.adapter]);

  const save = useCallback(async (next: CalibrationState, note?: string) => {
    try {
      const s = await calApi.save(L.adapter, next);
      setState(s);
      if (note) L.setMessage({ tone: "ok", text: note });
      return s;
    } catch (e) {
      L.setMessage({ tone: "warn", text: e instanceof Error ? e.message : String(e) });
      return null;
    }
  }, [L]);

  const active = state.presets.find((p) => p.id === state.active) ?? null;
  const applied = state.enabled && active ? active.calibration : null;

  // Comparison swatches: what the screen shows and what the keyboard receives.
  const appliedJson = applied ? JSON.stringify(applied) : null;
  useEffect(() => {
    if (!appliedJson || !L.backend) { setCorrected(SAMPLES); return; }
    calApi.correct(JSON.parse(appliedJson), SAMPLES).then(setCorrected).catch(() => setCorrected(SAMPLES));
  }, [appliedJson, L.backend]);

  const fx = L.hw.mode === "effect" ? L.effects.find((e) => e.id === (L.hw as { effect: number }).effect) : undefined;
  const support = calibrationSupport(L.source, L.hw, !!fx?.colour);

  let status: string;
  if (!L.backend) status = "The Peripheral Studio core is not running.";
  else if (!state.presets.length) status = `Not calibrated. The ${noun} shows its original colours. Calibrate Display creates your first preset.`;
  else if (!active) status = `No preset selected. The ${noun} shows its original colours.`;
  else if (!state.enabled) status = `Off. “${active.name}” is kept but not applied.`;
  else status = `“${active.name}” is applied to the ${noun}.`;

  const select = (id: string) => save({ ...state, active: id || null, enabled: id ? true : state.enabled });
  const item = (label: string, run: () => void, disabled = false) => (
    <button className="menu-item" disabled={disabled} onClick={() => { menu.setOpen(false); run(); }}>{label}</button>
  );

  return (
    <Card title="Color calibration" className="calcard"
      help={`Corrects the ${noun}'s colours so they match a display. It applies after every effect and to every profile; your display's own settings are never changed.`}
      extra={<Toggle checked={state.enabled && !!active} disabled={!L.backend || !active}
        onChange={(on) => save({ ...state, enabled: on }, on ? `Calibration “${active?.name}” applied.` : `Calibration off: the ${noun} shows its original colours.`)} />}>
      <p className="card-desc">{status}</p>

      <div className="prop">
        <span className="prop-label">Calibration preset</span>
        <div className="row">
          <Select value={state.active ?? ""} width={240} disabled={!L.backend || !state.presets.length}
            options={[{ value: "", label: state.presets.length ? "None (original colours)" : "No presets yet" }, ...state.presets.map((p) => ({ value: p.id, label: p.name }))]}
            onChange={select} />
          <div className="popover-anchor">
            <button className="iconbtn" ref={menu.ref} aria-label="Preset actions" disabled={!L.backend || !loaded} onClick={() => menu.setOpen(!menu.open)} aria-haspopup="menu" aria-expanded={menu.open}><More /></button>
            {menu.open && (
              <Popover anchor={menu.ref} onClose={menu.close} role="menu" width={220}>
                {item("Create new preset…", () => setWizard({ from: identityCalibration(), presetId: null }))}
                {item("Rename…", () => setDialog("rename"), !active)}
                {item("Duplicate", () => active && save({
                  ...state, presets: [...state.presets, { ...active, id: newId(), modified: 0, name: `${active.name} copy` }],
                }, `Duplicated “${active.name}”.`), !active)}
                {item("Delete…", () => setDialog("delete"), !active)}
              </Popover>
            )}
          </div>
        </div>
      </div>

      <div className="prop">
        <span className="prop-label">Comparison</span>
        <div className="calcompare" aria-label={`Display colour above, colour sent to the ${noun} below`}>
          <span className="calcompare-label">Display</span>
          {SAMPLES.map((c, i) => <span key={`a${i}`} className="calcompare-sw" style={{ background: c }} title={c} />)}
          <span className="calcompare-label">{Noun}</span>
          {corrected.map((c, i) => <span key={`b${i}`} className="calcompare-sw" style={{ background: c }} title={c} />)}
        </div>
        <span className="prop-hint">The {noun} row shows the values sent to the LEDs{applied ? ", after calibration" : " (no calibration applied)"}.</span>
      </div>

      <div className={`calsupport ${support.level}`}>
        <span className="badge">{support.level === "full" ? "Works with every effect" : support.level === "partial" ? "Works with some effects" : "Not used by this effect"}</span>
        <span className="small">{support.text}</span>
      </div>

      <div className="row wrap">
        <Button primary disabled={!L.backend || !loaded} onClick={() => setWizard({ from: active?.calibration ?? identityCalibration(), presetId: active?.id ?? null })}>Calibrate display</Button>
        <Button disabled={!L.backend || !active} title={active ? "Stops correcting colours. Your presets are kept." : "No calibration is applied."}
          onClick={() => save({ ...state, active: null, enabled: false }, `Calibration reset: the ${noun} shows its original colours. Your presets are kept.`)}>
          Reset calibration
        </Button>
      </div>

      {dialog === "rename" && active && (
        <NameDialog title="Rename preset" initial={active.name} onClose={() => setDialog(null)}
          onDone={(name) => save({ ...state, presets: state.presets.map((p) => (p.id === active.id ? { ...p, name } : p)) })} />
      )}
      {dialog === "delete" && active && (
        <Modal title="Delete preset" onClose={() => setDialog(null)}>
          <p className="muted">Delete “{active.name}”? {state.enabled ? `The ${noun} returns to its original colours.` : ""}</p>
          <div className="modal-actions">
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button primary onClick={() => { save({ ...state, active: null, enabled: false, presets: state.presets.filter((p) => p.id !== active.id) }, `Preset “${active.name}” deleted.`); setDialog(null); }}>Delete</Button>
          </div>
        </Modal>
      )}
      {wizard && (
        <CalibrationWizard
          from={wizard.from}
          preset={state.presets.find((p) => p.id === wizard.presetId) ?? null}
          onClose={() => setWizard(null)}
          onSave={async (name, calibration, update) => {
            const id = update ?? newId();
            const presets = update
              ? state.presets.map((p) => (p.id === update ? { ...p, name, calibration, modified: 0 } : p))
              : [...state.presets, { id, name, modified: 0, calibration }];
            const s = await save({ ...state, presets, enabled: true, active: id });
            if (s) L.setMessage({ tone: "ok", text: `Calibration “${name}” saved and applied.` });
            return !!s;
          }}
        />
      )}
    </Card>
  );
}
