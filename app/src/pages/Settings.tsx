import { useEffect, useState } from "react";
import { appInfo } from "../backend";
import { Card, FeatureRow } from "../components/Blocks";
import { Segmented, Toggle } from "../components/Controls";
import { motionMode, setMotion, useMotionSetting, type MotionSetting } from "../motion";
import { api, type Settings as AppSettings } from "../lighting/api";
import { invoke } from "@tauri-apps/api/core";
import { hasBackend, listDevices, type AppInfo } from "../backend";
import { UpdatesSettings } from "../updates/UpdateUI";
import { shell, type ShellPrefs, type ShellState } from "../shell";
import { Diagnostics } from "./Diagnostics";

export type SettingsTab = "general" | "updates" | "hardware" | "diagnostics" | "about";
export const SETTINGS_TABS: { id: SettingsTab; label: string }[] = [
  { id: "general", label: "General" },
  { id: "updates", label: "Updates" },
  { id: "hardware", label: "Hardware tests" },
  { id: "diagnostics", label: "Diagnostics" },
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
  // Models from the device database that use the shared Razer protocol: the connected ones, and
  // any allowed earlier (so the permission can be withdrawn while the device is unplugged).
  const [models, setModels] = useState<{ adapter: string; name: string; connected: boolean }[]>([]);
  useEffect(() => {
    if (!hasBackend()) return;
    Promise.all([listDevices(), invoke<{ id: string; vendor: string; model: string }[]>("device_database")])
      .then(([devices, db]) => {
        const shared = (a: string | null | undefined): a is string => !!a && !GATED.some((g) => g.adapter === a) && db.some((d) => d.id === a);
        const seen = new Map<string, { adapter: string; name: string; connected: boolean }>();
        for (const d of devices) {
          if (shared(d.adapter) && d.definition === d.adapter && d.vendor === "Razer") seen.set(d.adapter, { adapter: d.adapter, name: d.name, connected: true });
        }
        for (const a of settings?.permitted ?? []) {
          const d = db.find((x) => x.id === a);
          if (d && shared(a) && !seen.has(a)) seen.set(a, { adapter: a, name: `${d.vendor} ${d.model}`, connected: false });
        }
        setModels([...seen.values()]);
      })
      .catch(() => setModels([]));
  }, [settings?.permitted]);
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
      {models.map((m) => {
        const on = permitted.includes(m.adapter);
        return (
          <Card key={m.adapter} title={m.name} extra={<Toggle checked={on} disabled={!settings} onChange={(v) => set(m.adapter, v)} label={on ? "Allowed" : "Not allowed"} />}>
            <dl className="kv">
              <dt>Status</dt><dd>{on ? "Allowed and synchronised." : "Not allowed. Nothing is sent to the device."}{m.connected ? "" : " Not connected now."}</dd>
              <dt>Tested</dt><dd>Not yet tested on this model. It uses the shared Razer protocol, built from documented commands.</dd>
              <dt>Identity check</dt><dd>Reads the firmware version (a read-only query) before anything else is sent.</dd>
              <dt>Output</dt><dd>Live lighting frames, which are not stored in the device. Sensitivity and polling rate change only when you press Apply on its Performance page.</dd>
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

/** Start-up and tray: the login entry, a silent start, the close button and automatic restoring. */
function StartupCard() {
  const [st, setSt] = useState<ShellState | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (!hasBackend()) return;
    shell.state().then(setSt).catch((e) => setErr(String(e?.message ?? e)));
  }, []);
  const fail = (e: unknown) => setErr(String((e as Error)?.message ?? e));
  const save = (next: Partial<ShellPrefs>) => st && shell.setPrefs({ ...st.prefs, ...next }).then((s) => { setErr(null); setSt(s); }).catch(fail);
  const login = (v: boolean) => shell.setLogin(v).then((on) => { setErr(null); setSt((s) => s && { ...s, login: on }); }).catch(fail);
  const p = st?.prefs;
  const row = (label: string, note: string, checked: boolean, onChange: (v: boolean) => void, disabled = false) => (
    <div className="setting-row">
      <div className="setting-text"><span className="flabel">{label}</span><span className="fnote">{note}</span></div>
      <Toggle checked={checked} disabled={!st || disabled} onChange={onChange} />
    </div>
  );
  return (
    <Card title="Start-up and tray">
      {row("Launch Peripheral Studio when I sign in",
        st?.portable ? "This is a portable copy: it is started from its own folder, so move it before turning this on." : "Your lighting is restored as soon as you sign in.",
        !!st?.login, login)}
      {row("Start silently in the background",
        "No window, splash screen or taskbar button at sign-in: Peripheral Studio waits in the tray until you open it.",
        p?.start_silently ?? true, (v) => save({ start_silently: v }), !st?.login)}
      {row("Keep running in the tray when the window is closed",
        "Lighting keeps running. Exit Peripheral Studio from the tray menu. Off: the close button exits and devices return to their own lighting.",
        p?.close_to_tray ?? true, (v) => save({ close_to_tray: v }))}
      {row("Restore my lighting automatically",
        "Applies each device's active profile when Peripheral Studio starts and when the device reconnects or wakes.",
        p?.restore_lighting ?? true, (v) => save({ restore_lighting: v }))}
      {err && <p className="small upd-err">{err}</p>}
    </Card>
  );
}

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
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    appInfo().then(setInfo).catch(() => setInfo(null));
  }, []);

  if (tab === "hardware") return <HardwareTests />;
  if (tab === "diagnostics") return <Diagnostics />;
  if (tab === "updates") return <UpdatesSettings />;

  if (tab === "general") {
    return (
      <div className="stack">
        <StartupCard />
        <Card title="Application">
          <FeatureRow f={{ id: "app.language", page: "general", label: "Language", support: "not_implemented", note: "English only for now." }} />
        </Card>
        <InterfaceCard />
        <Card title="Privacy">
          <p style={{ color: "var(--text-2)", lineHeight: 1.5, margin: 0 }}>
            Peripheral Studio has no account and stores profiles on this computer only. Its only internet access is the update check: it downloads release information and updates from GitHub, and sends nothing about you or your devices (Settings › Updates can turn automatic checks off). Ambient Awareness samples the screen in memory, only while an ambient effect is running, and never saves or transmits it.
          </p>
        </Card>
      </div>
    );
  }
  return (
    <div className="stack">
      <Card title="Peripheral Studio">
        <dl className="kv">
          <dt>Version</dt><dd>{info?.version ?? "Unknown (no backend)"}{info?.beta_platform ? ` (${info.platform === "macos" ? "macOS" : "Linux"} beta)` : ""}</dd>
          {info?.data_dir && <><dt>Settings folder</dt><dd>{info.data_dir}</dd></>}
          {info?.extension_api != null && <><dt>Extensions</dt><dd>Extension API {info.extension_api}. Community extensions are planned; installed ones are kept in {info.extensions_dir} across updates. Extensions never run code in this version.</dd></>}
          {info?.migration_error && <><dt>Settings upgrade</dt><dd className="upd-err">{info.migration_error}</dd></>}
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
