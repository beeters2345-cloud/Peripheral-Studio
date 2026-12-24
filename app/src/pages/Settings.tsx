import { useEffect, useState, type ReactNode } from "react";
import { appInfo } from "../backend";
import { Card } from "../components/Blocks";
import { Segmented, Toggle } from "../components/Controls";
import { Collapse } from "../components/Motion";
import { levelOf, setMotion, systemReduced, useMotionSettings, type MotionIntensity } from "../motion";
import { api, type Settings as AppSettings } from "../lighting/api";
import { invoke } from "@tauri-apps/api/core";
import { hasBackend, listDevices, type AppInfo } from "../backend";
import { UpdatesSettings } from "../updates/UpdateUI";
import { shell, type ShellPrefs, type ShellState } from "../shell";
import { Diagnostics } from "./Diagnostics";
import { isTested } from "../types";

export type SettingsTab = "general" | "appearance" | "updates" | "hardware" | "diagnostics" | "about";
export const SETTINGS_TABS: { id: SettingsTab; label: string }[] = [
  { id: "general", label: "General" },
  { id: "appearance", label: "Appearance" },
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

/** Receiver permissions (ps-drivers receivers.rs), by maker. */
const RECEIVERS: Record<string, string> = { "receiver-logitech": "Logitech", "receiver-asus": "ASUS", "receiver-corsair": "Corsair" };

/** Devices without a definition that describe their own lights. */
const isSelfDescribing = (a?: string | null) => !!a && (a.startsWith("lamparray-") || a.startsWith("laptop-"));

function HardwareTests() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { api.settings().then(setSettings).catch((e) => setError(String(e?.message ?? e))); }, []);
  const permitted = settings?.permitted ?? [];
  // Untested models from the device database with a lighting driver: the connected ones, and
  // any allowed earlier (so the permission can be withdrawn while the device is unplugged).
  const [models, setModels] = useState<{ adapter: string; name: string; connected: boolean; razer: boolean }[]>([]);
  // Makers whose wireless receivers can say what is paired: connected ones, or allowed earlier.
  const [receivers, setReceivers] = useState<string[]>([]);
  // Devices with the standard lighting interface: they describe themselves, so no model is listed.
  const [standard, setStandard] = useState<{ adapter: string; name: string }[]>([]);
  useEffect(() => {
    if (!hasBackend()) return;
    Promise.all([listDevices(), invoke<{ id: string; vendor: string; model: string }[]>("device_database")])
      .then(([devices, db]) => {
        const shared = (a: string | null | undefined): a is string => !!a && !GATED.some((g) => g.adapter === a) && db.some((d) => d.id === a);
        const seen = new Map<string, { adapter: string; name: string; connected: boolean; razer: boolean }>();
        for (const d of devices) {
          if (shared(d.adapter) && d.definition === d.adapter && (d.vendor === "Razer" || !!d.lighting) && !isTested(d)) seen.set(d.adapter, { adapter: d.adapter, name: d.name, connected: true, razer: d.vendor === "Razer" });
        }
        for (const a of settings?.permitted ?? []) {
          const d = db.find((x) => x.id === a);
          if (d && shared(a) && !seen.has(a)) seen.set(a, { adapter: a, name: `${d.vendor} ${d.model}`, connected: false, razer: d.vendor === "Razer" });
        }
        setModels([...seen.values()]);
        const ids = [...devices.flatMap((d) => d.capabilities.features.map((f) => f.id)), ...(settings?.permitted ?? [])];
        const lamps = new Map(devices.filter((d) => isSelfDescribing(d.adapter)).map((d) => [d.adapter!, d.name]));
        for (const a of settings?.permitted ?? []) if (isSelfDescribing(a) && !lamps.has(a)) lamps.set(a, `${a.startsWith("laptop-") ? "Laptop lighting" : "Standard lighting device"} ${a.slice(-9).replace("-", ":").toUpperCase()} (not connected)`);
        setStandard([...lamps].map(([adapter, name]) => ({ adapter, name })));
        setReceivers([...new Set(ids.filter((id) => id in RECEIVERS))]);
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
              <dt>Tested</dt><dd>Not yet tested on this model. {m.razer ? "It uses the shared Razer protocol, built from documented commands." : "It uses its maker's lighting commands as documented by open-source projects."}</dd>
              <dt>Identity check</dt><dd>{m.razer ? "Reads the firmware version (a read-only query) before anything else is sent." : "Checks that the device has the documented lighting interface. A device without exactly that interface is left alone."}</dd>
              <dt>Output</dt><dd>Live lighting frames, which are not stored in the device.{m.razer ? " Sensitivity and polling rate change only when you press Apply on its Performance page." : ""}</dd>
            </dl>
          </Card>
        );
      })}
      {standard.map((m) => {
        const on = permitted.includes(m.adapter);
        return (
          <Card key={m.adapter} title={m.name} extra={<Toggle checked={on} disabled={!settings} onChange={(v) => set(m.adapter, v)} label={on ? "Allowed" : "Not allowed"} />}>
            <dl className="kv">
              <dt>Status</dt><dd>{on ? "Allowed and synchronised." : "Not allowed. Nothing is sent to the device."}</dd>
              <dt>Tested</dt><dd>Experimental: not yet tested on this device. It uses the standard interface behind Windows Dynamic Lighting.</dd>
              <dt>Identity check</dt><dd>Asks the device how many lights it has and where they are. A device that does not follow the standard exactly is left alone.</dd>
              <dt>Output</dt><dd>Live lighting frames, which are not stored in the device. It gets its own effect back when Sync is turned off.</dd>
            </dl>
          </Card>
        );
      })}
      {receivers.map((r) => {
        const on = permitted.includes(r);
        return (
          <Card key={r} title={`${RECEIVERS[r]} wireless receivers`} extra={<Toggle checked={on} disabled={!settings} onChange={(v) => set(r, v)} label={on ? "Allowed" : "Not allowed"} />}>
            <dl className="kv">
              <dt>Status</dt><dd>{on ? "Allowed. The devices the receiver names are shown on the dashboard." : "Not allowed. Nothing is sent to the receiver."}</dd>
              <dt>Tested</dt><dd>Experimental: not yet tested on a real receiver.</dd>
              <dt>Question</dt><dd>Asks which devices are paired, once each time the receiver is connected. It never pairs, unpairs or changes anything.</dd>
              <dt>Lighting</dt><dd>Not available over the receiver yet. Use the device's cable for lighting.</dd>
            </dl>
          </Card>
        );
      })}
    </div>
  );
}

const INTENSITY: { id: MotionIntensity; label: string; title: string }[] = [
  { id: "minimal", label: "Minimal", title: "Fades only: nothing moves" },
  { id: "standard", label: "Standard", title: "Short movements that show where things come from" },
  { id: "enhanced", label: "Enhanced", title: "The same movements with more travel" },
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

/** Settings › Appearance: interface motion. Applied at once and kept on this computer. */
function Appearance() {
  const m = useMotionSettings();
  const reduced = systemReduced();
  const level = levelOf(m, reduced);
  const row = (label: string, note: string, control: ReactNode) => (
    <div className="setting-row">
      <div className="setting-text"><span className="flabel">{label}</span><span className="fnote">{note}</span></div>
      {control}
    </div>
  );
  return (
    <div className="stack">
      <Card title="Motion">
        {row("Enable animations", "Off: pages, menus and controls change at once, with no transitions.",
          <Toggle checked={m.enabled} onChange={(enabled) => setMotion({ enabled })} />)}
        <Collapse open={m.enabled}>
          <div className="setting-group">
            {row("Animation intensity", INTENSITY.find((i) => i.id === m.intensity)!.title + ".",
              <Segmented items={INTENSITY} value={m.intensity} onChange={(intensity) => setMotion({ intensity })} />)}
            {row("Follow Windows' reduced motion setting",
              level === "minimal" && m.intensity !== "minimal" ? "Windows' animation effects are off, so Minimal is used now. Turn this off to use your own choice."
                : "When animation effects are turned off in Windows, Minimal is used.",
              <Toggle checked={m.followSystem} onChange={(followSystem) => setMotion({ followSystem })} />)}
          </div>
        </Collapse>
      </Card>
      <Card title="Lighting is not affected">
        <p className="card-desc" style={{ margin: 0 }}>
          These settings change this window only. Lighting effects, Ambient Awareness, Chroma Studio and their previews keep their own speed.
        </p>
      </Card>
    </div>
  );
}

export function Settings({ tab }: { tab: SettingsTab }) {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    appInfo().then(setInfo).catch(() => setInfo(null));
  }, []);

  if (tab === "appearance") return <Appearance />;
  if (tab === "hardware") return <HardwareTests />;
  if (tab === "diagnostics") return <Diagnostics />;
  if (tab === "updates") return <UpdatesSettings />;

  if (tab === "general") {
    return (
      <div className="stack">
        <StartupCard />
        <Card title="Privacy">
          <p style={{ color: "var(--text-2)", lineHeight: 1.5, margin: 0 }}>
            Peripheral Studio has no account and stores profiles on this computer only. It uses the internet for two things. The update check downloads release information and updates from GitHub (Settings › Updates can turn automatic checks off). The Community tab downloads the package list, and the packages you install, from GitHub once you have opened it. Neither sends anything about you or your devices. Ambient Awareness samples the screen in memory, only while an ambient effect is running, and never saves or transmits it.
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
          {info?.extension_api != null && <><dt>Extensions</dt><dd>Extension API {info.extension_api}. Community packages are kept in {info.extensions_dir} across updates. They cannot run code on this computer.</dd></>}
          {info?.migration_error && <><dt>Settings upgrade</dt><dd className="upd-err">{info.migration_error}</dd></>}
          <dt>Licence</dt><dd>Apache License 2.0</dd>
          <dt>Third-party software</dt><dd>Listed in THIRD_PARTY_NOTICES.md, shipped with the app.</dd>
        </dl>
      </Card>
      <Card title="Trademarks">
        <p style={{ color: "var(--text-2)", lineHeight: 1.5, margin: 0 }}>
          Product and company names, such as AULA, Razer and ASUS, are trademarks of their owners. Peripheral Studio is an independent project and is not affiliated with or endorsed by them. Device names are used only to identify compatible hardware.
        </p>
      </Card>
    </div>
  );
}
