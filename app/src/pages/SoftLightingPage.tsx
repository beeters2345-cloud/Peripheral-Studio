// LIGHTING page for devices without firmware effects (Razer Naga Pro, ASUS TUF A14 keyboard), in
// the same Synapse layout as the F75 page: the device on top, then BRIGHTNESS, calibration,
// SWITCH OFF LIGHTING (and the mouse's side plate) on the left and EFFECTS on the right. Every
// effect is rendered by Peripheral Studio and streamed while it runs; nothing is stored in the
// device. On the monochrome ASUS keyboard brightness is one of four real levels and only effects
// that make sense on one white zone can be chosen.
import { Card } from "../components/Blocks";
import { BubbleSlider, Check, PillSwitch, Segmented, Toggle } from "../components/Controls";
import { DeviceCanvas, deviceNoun, isMouse, isNaga } from "../devices/DeviceCanvas";
import {
  api, defaultEffect, EFFECT_TYPES, effectLabel, effectTypesFor, LEVEL_NAMES, monoSupport,
  type Effect, type EffectType, type HardwareLighting, type SidePlate,
} from "../lighting/api";
import { BrightnessResponseCard } from "../lighting/BrightnessResponseCard";
import { CalibrationCard } from "../lighting/CalibrationCard";
import { AdaptiveCard } from "../lighting/AdaptiveCard";
import { EffectEditor } from "../lighting/EffectEditor";
import { defaultQuick, useLighting, usePreviewFrames } from "../lighting/state";
import { MessageLine, SyncBar } from "./LightingPage";
import { TestDeviceCard } from "../lighting/TestDevice";
import { ConnectionCard } from "../lighting/ConnectionCard";

type Quick = Extract<HardwareLighting, { mode: "quick" }>;

const PLATES: { id: SidePlate; label: string; title: string }[] = [
  { id: "twelve", label: "12 buttons", title: "The 12-button plate: lit" },
  { id: "six", label: "6 buttons", title: "The 6-button plate: unlit" },
  { id: "two", label: "2 buttons", title: "The 2-button plate: unlit" },
];

/** Brightness fraction → nearest of the keyboard's four levels. */
export const levelOf = (b: number) => Math.max(0, Math.min(3, Math.round(b * 3)));

export function SoftLightingPage({ onOpenStudio }: { onOpenStudio: () => void }) {
  const L = useLighting();
  const frame = usePreviewFrames(L.device.id);
  const studio = L.source === "studio";
  const mono = L.model?.kind === "monochrome";
  const mouse = isMouse(L.device);
  const plate: SidePlate = L.settings?.naga_side_plate ?? "twelve";
  const hw: Quick = L.hw.mode === "quick" ? L.hw : (defaultQuick() as Quick);
  const fx = hw.effect;

  const brightness = studio ? L.scene.brightness : hw.brightness;
  const setBrightness = (b: number) => {
    if (studio) L.setScene({ ...L.scene, brightness: b }, false);
    else L.setHw({ ...hw, brightness: b });
  };
  const choose = (t: EffectType) => {
    if (t === fx.type) return;
    let e: Effect = defaultEffect(t);
    // Monochrome: white only; the backlight cannot show colours.
    if (mono && "color" in e) e = { ...e, color: "#ffffff" } as Effect;
    if (mono && "colors" in e && Array.isArray(e.colors)) e = { ...e, colors: ["#ffffff"] } as Effect;
    L.setHw({ ...hw, effect: e });
  };
  const offered = effectTypesFor(L.model);
  const so = L.power.switch_off;
  const setSo = (p: Partial<typeof so>) => L.setPower({ ...L.power, switch_off: { ...so, ...p } });
  const keyHint = mono
    ? "Plays when you press any key on the laptop keyboard (or click it with the preview)."
    : "Plays when you click a zone in the preview.";

  return (
    <div className="lighting">
      <MessageLine />
      <div className={`kbstage${mouse ? " mouse" : ""}`}>
        <DeviceCanvas device={L.device} plate={plate} colors={frame?.colors} width="100%" tint={0.28}
          mode={fx.type === "reactive" || (fx.type === "keyframes" && fx.trigger === "key_press") ? "press" : "none"}
          onPress={(slot) => L.backend && api.previewKey(L.device.id, slot).catch(() => {})} />
        {mono && <div className="preview-note">Preview shows the backlight level the keyboard gets: {LEVEL_NAMES[levelOf(frame ? hexLevel(frame.colors[0]) : brightness)]}.</div>}
      </div>
      <SyncBar />

      <div className="cardgrid">
        <div className="cardcol">
          <ConnectionCard />
          <TestDeviceCard />

          <Card title="Brightness" help={mono
            ? "The keyboard backlight has four levels: Off, Low, Medium and High. Effects are rounded to these levels; nothing in between is simulated."
            : "Lighting brightness for this profile. Peripheral Studio scales the colours it sends; the mouse's stored brightness is never changed."}
            extra={<Toggle checked={L.power.lights_on} onChange={(on) => L.setPower({ ...L.power, lights_on: on })} />}>
            {mono ? (
              <Segmented items={LEVEL_NAMES.map((n, i) => ({ id: String(i), label: n }))} value={String(levelOf(brightness))}
                onChange={(v) => setBrightness(Number(v) / 3)} />
            ) : (
              <BubbleSlider value={Math.round(brightness * 100)} min={0} max={100} onChange={(v) => setBrightness(v / 100)}
                disabled={!L.power.lights_on} reason="Lighting is switched off." />
            )}
          </Card>

          {mono ? <BrightnessResponseCard /> : <CalibrationCard />}
          {mouse && !mono && <AdaptiveCard />}

          {isNaga(L.device) && (
            <Card title="Side plate" help="The Naga Pro has swappable side plates. Only the 12-button plate has lighting, and the mouse does not report which plate is fitted, so choose it here.">
              <PillSwitch items={PLATES} value={plate} onChange={(p) => L.setSidePlate(p)} />
              <p className="card-desc">{plate === "twelve" ? "The side panel is lit." : "This plate has no lighting: the side zone stays off and is not sent any colour."}</p>
            </Card>
          )}

          <Card title="Switch off lighting" help="Peripheral Studio turns the lighting off and back on while it is running.">
            <div className="checks">
              <Check checked={so.display_off} label="When display is turned off" onChange={(v) => setSo({ display_off: v })} />
              <Check checked={so.idle} label="When idle for (minutes)" onChange={(v) => setSo({ idle: v })} />
            </div>
            <div className="indent">
              <BubbleSlider value={so.idle_minutes} min={1} max={15} disabled={!so.idle} onChange={(v) => setSo({ idle_minutes: v })} />
            </div>
            <div className="checks">
              <Check checked={!!so.battery} label="On battery power" onChange={(v) => setSo({ battery: v })} />
            </div>
            {so.battery && (
              <div className="indent">
                <span className="prop-label">Brightness limit</span>
                {mono ? (
                  <Segmented items={LEVEL_NAMES.map((n, i) => ({ id: String(i), label: n }))} value={String(levelOf((so.battery_brightness ?? 50) / 100))}
                    onChange={(v) => setSo({ battery_brightness: Math.round((Number(v) / 3) * 100) })} />
                ) : (
                  <BubbleSlider value={so.battery_brightness ?? 50} min={0} max={100} onChange={(v) => setSo({ battery_brightness: v })} format={(v) => `${v}%`} />
                )}
                <span className="prop-label">Switch off when idle for (minutes)</span>
                <BubbleSlider value={so.battery_idle_minutes ?? 1} min={1} max={15} onChange={(v) => setSo({ battery_idle_minutes: v })} />
              </div>
            )}
          </Card>
        </div>

        <div className="cardcol">
          <Card title="Effects" help={`Quick Effects are single effects; Advanced Effects are your Chroma Studio layers. Peripheral Studio renders both and sends them to the ${deviceNoun(L.device)} while it runs; nothing is stored in the device.`}>
            <PillSwitch items={[{ id: "hardware", label: "Quick Effects" }, { id: "studio", label: "Advanced Effects" }]} value={L.source} onChange={L.setSource} />
            {!studio ? (
              <>
                <p className="card-desc">{mono
                  ? "Effects for the white backlight. Effects that need colours or separate keys cannot be shown on this keyboard."
                  : isNaga(L.device)
                    ? "Effects for the scroll wheel, logo and side panel, rendered by Peripheral Studio."
                    : `Effects for every lighting zone of the ${deviceNoun(L.device)}, rendered by Peripheral Studio across its physical layout.`}</p>
                <div className="fx-grid" role="radiogroup" aria-label="Quick effect">
                  {EFFECT_TYPES.filter((e) => e.type !== "paint").map((e) => {
                    const ok = offered.some((o) => o.type === e.type);
                    const why = mono ? monoSupport(e.type) : null;
                    return (
                      <button key={e.type} role="radio" aria-checked={fx.type === e.type} disabled={!ok}
                        className={`fx-choice${fx.type === e.type ? " on" : ""}`}
                        title={!ok ? (why && !why.ok ? why.note : "Not available on this device") : why?.note ?? e.label}
                        onClick={() => choose(e.type)}>
                        {e.label}
                        {!ok && <span className="fx-why">Not supported</span>}
                      </button>
                    );
                  })}
                </div>
                {mono && monoSupport(fx.type).ok && monoSupport(fx.type).note && <p className="muted small">{monoSupport(fx.type).note}</p>}
                <div className="cs-panel embedded">
                  <EffectEditor mono={mono} embedded keyHint={keyHint} devices={[L.device]}
                    layer={{ id: "quick", name: effectLabel(fx.type), visible: true, opacity: 1, blend: "normal", effect: fx, mask: null, group: null }}
                    onChange={(patch) => patch.effect && L.setHw({ ...hw, effect: patch.effect })}
                    brush="#ffffff" onBrush={() => {}} />
                </div>
              </>
            ) : (
              <>
                <p className="card-desc">Advanced effects are layered effects made in Chroma Studio, streamed while Peripheral Studio runs.</p>
                <div className="effectrow">
                  <span className="scene-name">Chroma Studio effect</span>
                  <span className="badge">Software</span>
                </div>
                <div className="chips">
                  {[...L.scene.layers].reverse().map((l) => (
                    <span key={l.id} className={`chip${l.visible ? "" : " off"}`}>{l.name || effectLabel(l.effect.type)}</span>
                  ))}
                  {!L.scene.layers.length && <span className="muted small">No layers yet.</span>}
                </div>
                <div className="row wrap"><button className="btn primary" onClick={onOpenStudio}>Open Chroma Studio</button></div>
              </>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}

const hexLevel = (h?: string) => (h ? parseInt(h.slice(1, 3), 16) / 255 : 0);

