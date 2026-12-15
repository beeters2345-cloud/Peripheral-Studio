import { useEffect, useState } from "react";
import { appInfo } from "../backend";
import { Card, FeatureRow } from "../components/Blocks";
import { Segmented, Toggle } from "../components/Controls";
import { motionMode, setMotion, useMotionSetting, type MotionSetting } from "../motion";
import { api, type Settings as AppSettings } from "../lighting/api";

export type SettingsTab = "general" | "hardware" | "about";
export const SETTINGS_TABS: { id: SettingsTab; label: string }[] = [
  { id: "general", label: "General" },
  { id: "hardware", label: "Hardware tests" },
  { id: "about", label: "About" },
];

/** Devices whose first hardware contact needs the owner's permission (lighting.rs PERMISSION_ADAPTERS). */
const GATED: { adapter: string; name: string; sends: string; output: string }[] = [
  {
    adapter: "razer-naga-pro",
    name: "Razer Naga Pro",
    sends: "Reads the firmware version over the mouse's control channel (interface 0, as OpenRGB and Synapse use it) to confirm it is a Naga Pro.",
    output: "Live lighting frames for the wheel, logo and side panel, the same volatile frames Synapse streams; the mouse acknowledges each one. Nothing is written to the mouse's memory, and its stored brightness is never changed. Verified on your Naga Pro (wired): colours, zones and animation.",
  },
  {
    adapter: "asus-tuf-a14",
    name: "ASUS TUF Gaming A14 keyboard",
    sends: "Asks the laptop's ASUS ACPI interface whether the keyboard backlight device is present and reads its level (Off, Low, Medium or High).",
    output: "Sets one of the four backlight levels (the same ACPI call the Fn keys and G-Helper use), at most four times a second and only when the level changes, and reads each level back. Fn-key changes are kept. When Peripheral Studio stops, the level it found is restored if it had switched the light off. Verified on your FA401WV: all four levels.",
  },
];

function HardwareTests() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { api.settings().then(setSettings).catch((e) => setError(String(e?.message ?? e))); }, []);
  const permitted = settings?.permitted ?? [];
  const set = (adapter: string, on: boolean) =>
    api.setPermission(adapter, on).then(setSettings).catch((e) => setError(String(e?.message ?? e)));
  return (
    <div className="stack">
      <Card title="Hardware tests">
        <p className="card-desc">
          Peripheral Studio sends these devices nothing, not even an identity check, until you allow them. Allowing a device here turns
          on its Sync as well; turning on Sync on the device's Lighting page allows it too. Switch it off here to stop all contact.
        </p>
        {error && <p className="muted small">{error}</p>}
      </Card>
      {GATED.map((g) => {
        const on = permitted.includes(g.adapter);
        return (
          <Card key={g.adapter} title={g.name} extra={<Toggle checked={on} disabled={!settings} onChange={(v) => set(g.adapter, v)} label={on ? "Allowed" : "Not allowed"} />}>
            <dl className="kv">
              <dt>Status</dt><dd>{on ? "Allowed and synchronised. The device's Lighting page shows whether it is responding." : "Not allowed. Nothing is sent to the device."}</dd>
              <dt>Identity check</dt><dd>{g.sends}</dd>
              <dt>Lighting output</dt><dd>{g.output}</dd>
            </dl>
          </Card>
        );
      })}
    </div>
  );
}

const MOTION: { id: MotionSetting; label: string; title: string }[] = [
  { id: "system", label: "Match Windows", title: "Follow Windows' Animation effects setting" },
  { id: "full", label: "Full", title: "All interface transitions" },
  { id: "reduced", label: "Reduced", title: "Fades only, no movement" },
  { id: "off", label: "Off", title: "No interface animation" },
];

function InterfaceCard() {
  const setting = useMotionSetting();
  const mode = motionMode(setting);
  return (
    <Card title="Interface">
      <div className="setting-row">
        <div className="setting-text">
          <span className="flabel">Animations</span>
          <span className="fnote">
            {setting === "system" ? `Windows currently asks for ${mode === "full" ? "full" : "reduced"} motion. ` : ""}
            Only affects this window. Lighting effects keep their own speed.
          </span>
        </div>
        <Segmented items={MOTION} value={setting} onChange={setMotion} />
      </div>
    </Card>
  );
}

export function Settings({ tab }: { tab: SettingsTab }) {
  const [info, setInfo] = useState<{ version: string; license: string } | null>(null);
  useEffect(() => {
    appInfo().then(setInfo).catch(() => setInfo(null));
  }, []);

  if (tab === "hardware") return <HardwareTests />;

  if (tab === "general") {
    return (
      <div className="stack">
        <Card title="Application">
          <FeatureRow f={{ id: "app.tray", page: "general", label: "Keep running in the tray when the window is closed", support: "software", note: "Always on: closing the window hides it. Use Quit in the tray menu to exit." }} />
          <FeatureRow f={{ id: "app.startup", page: "general", label: "Launch at Windows startup", support: "not_implemented", note: "Arrives with the installer in Stage 7." }} />
          <FeatureRow f={{ id: "app.language", page: "general", label: "Language", support: "not_implemented", note: "English only for now." }} />
        </Card>
        <InterfaceCard />
        <Card title="Privacy">
          <p style={{ color: "var(--text-2)", lineHeight: 1.5, margin: 0 }}>
            Peripheral Studio works offline. It has no account, sends nothing over the internet and stores profiles on this computer only. Ambient Awareness samples the screen in memory, only while an ambient effect is running, and never saves or transmits it.
          </p>
        </Card>
      </div>
    );
  }
  return (
    <div className="stack">
      <Card title="Peripheral Studio">
        <dl className="kv">
          <dt>Version</dt><dd>{info?.version ?? "Unknown (no backend)"}</dd>
          <dt>Licence</dt><dd>Apache License 2.0</dd>
          <dt>Third-party software</dt><dd>Listed in THIRD_PARTY_NOTICES.md, shipped with the app.</dd>
        </dl>
      </Card>
      <Card title="Trademarks">
        <p style={{ color: "var(--text-2)", lineHeight: 1.5, margin: 0 }}>
          AULA, Razer and ASUS are trademarks of their owners. Peripheral Studio is an independent project and is not affiliated with or endorsed by them. Device names are used only to identify compatible hardware.
        </p>
      </Card>
    </div>
  );
}
