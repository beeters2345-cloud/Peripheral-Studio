import { useEffect, useState } from "react";
import { appInfo } from "../backend";
import { Card, FeatureRow } from "../components/Blocks";

export type SettingsTab = "general" | "about";
export const SETTINGS_TABS: { id: SettingsTab; label: string }[] = [
  { id: "general", label: "General" },
  { id: "about", label: "About" },
];

export function Settings({ tab }: { tab: SettingsTab }) {
  const [info, setInfo] = useState<{ version: string; license: string } | null>(null);
  useEffect(() => {
    appInfo().then(setInfo).catch(() => setInfo(null));
  }, []);

  if (tab === "general") {
    return (
      <div className="stack">
        <Card title="Application">
          <FeatureRow f={{ id: "app.tray", page: "general", label: "Keep running in the tray when the window is closed", support: "software", note: "Always on: closing the window hides it. Use Quit in the tray menu to exit." }} />
          <FeatureRow f={{ id: "app.startup", page: "general", label: "Launch at Windows startup", support: "not_implemented", note: "Arrives with the installer in Stage 7." }} />
          <FeatureRow f={{ id: "app.language", page: "general", label: "Language", support: "not_implemented", note: "English only for now." }} />
        </Card>
        <Card title="Privacy">
          <p style={{ color: "var(--text-2)", lineHeight: 1.5, margin: 0 }}>
            Peripheral Studio works offline. It has no account, sends nothing over the internet and stores profiles on this computer only. Screen-reactive lighting, when it arrives, samples the screen in memory and never saves or transmits it.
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
          AULA and Razer are trademarks of their owners. Peripheral Studio is an independent project and is not affiliated with or endorsed by them. Device names are used only to identify compatible hardware.
        </p>
      </Card>
    </div>
  );
}
