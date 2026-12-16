// IDENTIFY LIGHTING ZONES: lights one LED of the mouse at a time so the owner can see which
// physical part it is, name it, and pick the faulty one for adaptive calibration.
//
// * Runs only when the owner opens it (never at start-up, detection or in development).
// * The LED being identified shows a dim white (25 %), a conservative level chosen to stay below
//   the brightness at which the owner's faulty zone misbehaves; the other zones are off so the
//   lit one is unmistakable. Everything is streamed (nothing is stored in the mouse) and the
//   previous lighting returns as soon as the dialog closes.
// * Peripheral Studio cannot see the LEDs: the owner says what is lit. The drawing only shows
//   where the device layout places the LED.
import { useEffect, useRef, useState } from "react";
import { Button } from "../components/Controls";
import { DeviceCanvas } from "../devices/DeviceCanvas";
import { adaptiveApi } from "./adaptive";
import { Modal } from "./ProfileBar";
import { useLighting } from "./state";
import type { Zone } from "./AdaptiveCard";

/** 25 % white. */
export const IDENTIFY_COLOR = "#404040";

export function IdentifyZones({ zones, onName, onSelect, onClose }: {
  zones: Zone[];
  onName: (slot: number, name: string) => void;
  onSelect: (slot: number) => void;
  onClose: () => void;
}) {
  const L = useLighting();
  const device = L.device.id;
  const [i, setI] = useState(0);
  const [names, setNames] = useState<Record<number, string>>(() => Object.fromEntries(zones.map((z) => [z.slot, z.name ?? ""])));
  const [error, setError] = useState<string | null>(null);
  const done = useRef(false);
  const z = zones[Math.min(i, zones.length - 1)];

  // Light the current LED alone.
  useEffect(() => {
    if (!L.backend || !z || done.current) return;
    setError(null);
    adaptiveApi.zoneTest(device, { slots: [z.slot], color: IDENTIFY_COLOR, others: "#000000" })
      .catch((e) => setError(String(e?.message ?? e)));
  }, [device, z?.slot, L.backend]); // eslint-disable-line react-hooks/exhaustive-deps
  // The previous lighting comes back however the dialog closes.
  useEffect(() => () => { if (L.backend) adaptiveApi.zoneTest(device, null).catch(() => {}); }, [device, L.backend]);

  const finish = (select?: number) => {
    if (done.current) return;
    done.current = true;
    for (const x of zones) {
      const n = (names[x.slot] ?? "").trim();
      if (n !== (x.name ?? "")) onName(x.slot, n);
    }
    if (L.backend) adaptiveApi.zoneTest(device, null).catch(() => {});
    if (select != null) onSelect(select);
    onClose();
  };

  if (!z) return null;
  const n = L.device.layout?.led_slots ?? zones.length;
  const colors = Array.from({ length: n }, (_, s) => (s === z.slot ? "#f2f2f2" : "#1c1c1c"));
  const last = i >= zones.length - 1;
  return (
    <Modal title="Identify lighting zones" onClose={() => finish()}>
      <div className="adident">
        <p className="adident-step muted small">Zone {i + 1} of {zones.length}</p>
        <div className="adident-body">
          <div className="adident-device"><DeviceCanvas device={L.device} colors={colors} width="100%" tint={0.28} outlined={new Set([z.slot])} /></div>
          <div className="adident-text">
            <p><strong>{z.hw}</strong> is lit dim white on the mouse; the other zones are off for now. Look at the mouse: which part is lit?</p>
            <label className="prop-label" htmlFor="adident-name">Name for {z.hw}</label>
            <input id="adident-name" className="text" value={names[z.slot] ?? ""} maxLength={40} placeholder="For example: Side panel"
              onChange={(e) => setNames((m) => ({ ...m, [z.slot]: e.target.value }))} />
            <p className="muted small">The drawing places this LED at the layout's “{z.layoutLabel}” position. That comes from the device layout, not from your mouse: trust what you see.</p>
            {!L.backend && <p className="warn-text small">The Peripheral Studio core is not running, so nothing is lit.</p>}
            {error && <p className="warn-text small">Could not light the zone: {error}</p>}
            <p className="muted small">If nothing lights up, check that Sync is on for the mouse. The test is shown at 25 % brightness to stay clear of the fault, and your lighting returns when you close this.</p>
          </div>
        </div>
        <div className="modal-actions">
          <Button disabled={i === 0} onClick={() => setI(i - 1)}>Previous</Button>
          {!last ? <Button onClick={() => setI(i + 1)}>Next zone</Button> : <Button onClick={() => finish()}>Done</Button>}
          <Button primary onClick={() => finish(z.slot)}>Calibrate this zone</Button>
        </div>
      </div>
    </Modal>
  );
}
