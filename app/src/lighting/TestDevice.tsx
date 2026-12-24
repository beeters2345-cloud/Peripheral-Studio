// TEST THIS DEVICE: a short guided check for models nobody has tested yet. It lights one light at
// a time, the owner says what they see, and the answers become a report file.
//
// * Runs only from the owner's button, and only once Sync is on for the device.
// * Uses the same streamed test colours as zone identification: nothing is stored in the device,
//   and the previous lighting returns however the dialog closes.
// * The report is shown in full first. The app uploads nothing: sharing opens a public form in the browser.
import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card } from "../components/Blocks";
import { Button } from "../components/Controls";
import { DeviceCanvas, deviceNoun } from "../devices/DeviceCanvas";
import { isTested } from "../types";
import { adaptiveApi } from "./adaptive";
import { Modal } from "./ProfileBar";
import { useLighting } from "./state";

type Colour = "red" | "green" | "blue" | "white";
type Answer =
  | { step: "dark"; ok: boolean }
  | { step: "light"; led: number; key: string; seen: "this" | "another" | "nothing" | "several" }
  | { step: "colour"; sent: Colour; seen: Colour | "other" }
  | { step: "returned"; seen: "yes" | "after_replug" | "no" };

/** Dim on purpose: enough to see, far from full current. */
const DIM: Record<Colour, string> = { red: "#500000", green: "#005000", blue: "#000050", white: "#404040" };
const SHOWN: Record<Colour, string> = { red: "#f03030", green: "#30d050", blue: "#4060ff", white: "#f2f2f2" };
const PROJECT = "https://github.com/beeters2345-cloud/Peripheral-Studio";
const COLOURS: Colour[] = ["red", "green", "blue", "white"];

type Step = { kind: "dark" } | { kind: "light"; led: number; key: string } | { kind: "colour"; led: number; sent: Colour } | { kind: "choice" } | { kind: "returned" };

export function TestDeviceCard() {
  const L = useLighting();
  const [open, setOpen] = useState(false);
  const noun = deviceNoun(L.device);
  if (!L.backend || isTested(L.device) || !L.device.layout) return null;
  return (
    <Card title={`Test this ${noun}`} help="Checks that each light is where the drawing says and shows the right colour. Nothing is stored in the device."
      extra={<Button disabled={!L.hardwareOutput} onClick={() => setOpen(true)}>Start test</Button>}>
      <p className="card-desc">
        Nobody has tested this model with Peripheral Studio yet. The test lights one light at a time and asks what you see. It takes about two
        minutes and ends with a report you can read, save and share. The app uploads nothing by itself.
      </p>
      {!L.hardwareOutput && <p className="muted small">Turn on Sync first.</p>}
      {open && <TestDevice onClose={() => setOpen(false)} />}
    </Card>
  );
}

function TestDevice({ onClose }: { onClose: () => void }) {
  const L = useLighting();
  const device = L.device.id;
  const noun = deviceNoun(L.device);
  const layout = L.device.layout!;
  const builtIn = L.adapter.startsWith("laptop-");
  const lights = useMemo(() => {
    const seen = new Set<number>();
    // Reading order, so the first, middle and last light are far apart on the device.
    return [...layout.keys].sort((a, b) => Math.round(a.y) - Math.round(b.y) || a.x - b.x).filter((k) => k.led != null && !seen.has(k.led) && seen.add(k.led)).map((k) => ({ led: k.led as number, key: k.label.trim() || k.id }));
  }, [layout]);
  const [steps, setSteps] = useState<Step[]>(() => {
    const picks = [...new Set([0, Math.floor(lights.length / 2), lights.length - 1])].map((i) => lights[i]);
    return [
      { kind: "dark" },
      { kind: "light", ...picks[0] },
      ...COLOURS.map((sent): Step => ({ kind: "colour", led: picks[0].led, sent })),
      ...picks.slice(1).map((p): Step => ({ kind: "light", ...p })),
      ...(lights.length > picks.length ? [{ kind: "choice" } as Step] : []),
      { kind: "returned" },
    ];
  });
  const [i, setI] = useState(0);
  const [answers, setAnswers] = useState<Record<number, Answer>>({});
  const [notes, setNotes] = useState("");
  const [report, setReport] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const s: Step | undefined = steps[i];

  // Show what the current step asks about.
  useEffect(() => {
    const test = !s || s.kind === "choice" || s.kind === "returned" ? null
      : { slots: s.kind === "dark" ? [] : [s.led], color: s.kind === "dark" ? "#000000" : DIM[s.kind === "colour" ? s.sent : "blue"], others: "#000000" };
    adaptiveApi.zoneTest(device, test).catch((e) => setMessage(String(e?.message ?? e)));
    // The return of the device's own lighting can only be seen once nothing is sent.
    if (s?.kind === "returned") void L.setHardwareOutput(false);
  }, [device, i, steps]); // eslint-disable-line react-hooks/exhaustive-deps
  // The previous lighting comes back however the dialog closes. If the test turned Sync off,
  // it stays off, so a device that misbehaved is left alone.
  useEffect(() => () => { adaptiveApi.zoneTest(device, null).catch(() => {}); }, [device]);

  const list = () => steps.map((_, n) => answers[n]).filter((a): a is Answer => !!a);
  const answer = (a: Answer) => { setAnswers((m) => ({ ...m, [i]: a })); setMessage(null); setI(i + 1); };
  const everyLight = () => {
    const done = new Set(steps.flatMap((x) => (x.kind === "light" ? [x.led] : [])));
    const rest = lights.filter((l) => !done.has(l.led)).map((l): Step => ({ kind: "light", ...l }));
    setSteps((all) => [...all.slice(0, i), ...rest, ...all.slice(i + 1)]);
  };
  const today = () => { const d = new Date(); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };
  const make = () => invoke<string>("compat_report", { device, answers: list(), notes, date: today() })
    .then((t) => { setReport(t); setMessage(null); }).catch((e) => setMessage(String(e?.message ?? e)));
  const saveReport = async () => {
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({ defaultPath: `compatibility-${(L.device.definition ?? L.adapter).replace(/[^a-z0-9-]/gi, "-")}.json`, filters: [{ name: "Compatibility report", extensions: ["json"] }] });
      if (!path) return;
      await invoke("compat_save", { path, text: report });
      setMessage(`Saved: ${path}`);
    } catch (e) { setMessage(String((e as Error)?.message ?? e)); }
  };

  /** Opens the public report form; the owner pastes and submits it there. The app sends nothing. */
  const [asked, setAsked] = useState(false);
  const submit = async () => {
    try {
      await navigator.clipboard.writeText(report!);
      const q = new URLSearchParams({ template: "compatibility_report.yml", title: `Compatibility report: ${L.device.name}` });
      await invoke("open_project_page", { url: `${PROJECT}/issues/new?${q}` });
      setMessage("The report is on the clipboard. Paste it into the form in your browser.");
      setAsked(false);
    } catch (e) { setMessage(String((e as Error)?.message ?? e)); }
  };

  const lit = s && (s.kind === "light" || s.kind === "colour") ? s.led : -1;
  const tone = s?.kind === "colour" ? SHOWN[s.sent] : SHOWN.blue;
  const colors = Array.from({ length: layout.led_slots }, (_, n) => (n === lit ? tone : "#1c1c1c"));
  return (
    <Modal title={`Test this ${noun}`} onClose={onClose}>
      <div className="adident">
        <p className="adident-step muted small">{s ? `Step ${i + 1} of ${steps.length}` : "Report"}</p>
        {s ? (
          <>
            <div className={`adident-body${L.device.kind === "keyboard" ? " wide" : ""}`}>
              <div className="adident-device"><DeviceCanvas device={L.device} colors={colors} width="100%" tint={0.28} outlined={lit >= 0 ? new Set([lit]) : undefined} /></div>
              <div className="adident-text">
                {s.kind === "dark" && <p>All lights should be off now. Are they?</p>}
                {s.kind === "light" && <p>Only <strong>{s.key}</strong> should be lit, in dim blue. What do you see?</p>}
                {s.kind === "colour" && <p>The same light has a colour now. Which one do you see on the {noun}?</p>}
                {s.kind === "choice" && <p>The short test is done. Do you want to check the other {lights.length - steps.filter((x) => x.kind === "light").length} lights too? That proves the whole drawing.</p>}
                {s.kind === "returned" && <p>Sync is off now, so the {noun} should show its own lighting again. Does it? {builtIn ? "If not, answer No and restart the laptop when it suits you." : "If not, unplug it and plug it in again."}</p>}
              </div>
            </div>
            <div className="modal-actions">
              <Button disabled={i === 0 || s.kind === "returned"} onClick={() => setI(i - 1)}>Back</Button>
              {s.kind === "dark" && <><Button onClick={() => answer({ step: "dark", ok: false })}>No, some are lit</Button><Button primary onClick={() => answer({ step: "dark", ok: true })}>Yes, all off</Button></>}
              {s.kind === "light" && <>
                <Button onClick={() => answer({ step: "light", led: s.led, key: s.key, seen: "nothing" })}>Nothing</Button>
                <Button onClick={() => answer({ step: "light", led: s.led, key: s.key, seen: "several" })}>Several</Button>
                <Button onClick={() => answer({ step: "light", led: s.led, key: s.key, seen: "another" })}>Another light</Button>
                <Button primary onClick={() => answer({ step: "light", led: s.led, key: s.key, seen: "this" })}>This light</Button>
              </>}
              {s.kind === "colour" && <>{COLOURS.map((c) => <Button key={c} onClick={() => answer({ step: "colour", sent: s.sent, seen: c })}>{c[0].toUpperCase() + c.slice(1)}</Button>)}<Button onClick={() => answer({ step: "colour", sent: s.sent, seen: "other" })}>Something else</Button></>}
              {s.kind === "choice" && <><Button onClick={() => setI(i + 1)}>Skip</Button><Button primary onClick={everyLight}>Check every light</Button></>}
              {s.kind === "returned" && <>
                <Button onClick={() => answer({ step: "returned", seen: "no" })}>No</Button>
                {!builtIn && <Button onClick={() => answer({ step: "returned", seen: "after_replug" })}>After plugging in again</Button>}
                <Button primary onClick={() => answer({ step: "returned", seen: "yes" })}>Yes</Button>
              </>}
            </div>
          </>
        ) : (
          <>
            {report == null ? (
              <>
                <label className="prop-label" htmlFor="compat-notes">Anything else you noticed? (optional)</label>
                <textarea id="compat-notes" className="text" rows={3} maxLength={1000} value={notes} onChange={(e) => setNotes(e.target.value)} />
                <p className="muted small">The report names the model, the USB ids and your answers. It leaves out serial numbers, your name and folders.</p>
              </>
            ) : (
              <>
                <pre className="compat-report">{report}</pre>
                <p className="muted small">{asked
                  ? "This opens a public form on GitHub in your browser, where your GitHub name is shown. The report is copied so you can paste it there. Nothing is sent until you submit the form yourself."
                  : "This is everything in the report. It stays on this computer unless you share it."}</p>
              </>
            )}
            <div className="modal-actions">
              <Button onClick={onClose}>Close</Button>
              {report == null ? <Button primary onClick={make}>Show report</Button> : <>
                <Button onClick={saveReport}>Save report</Button>
                <Button primary onClick={() => (asked ? void submit() : setAsked(true))}>{asked ? "Open the form" : "Share on GitHub…"}</Button>
              </>}
            </div>
          </>
        )}
        {message && <p className="small muted">{message}</p>}
      </div>
    </Modal>
  );
}
