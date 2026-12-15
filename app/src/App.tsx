import { useCallback, useEffect, useState } from "react";
import { hasBackend, listDevices, onDevices } from "./backend";
import { NavBar, Pills, TabStrip, tabKey, type Tab } from "./components/Chrome";
import { DeskPage } from "./desk/DeskPage";
import { LightingProvider } from "./lighting/state";
import { DevicePage, DeviceSubnav } from "./pages/Device";
import { Dashboard, DeviceList, GlobalShortcuts, HOME_TABS, type HomeTab } from "./pages/Home";
import { Settings, SETTINGS_TABS, type SettingsTab } from "./pages/Settings";
import type { DeviceInfo } from "./types";

interface Location {
  tab: Tab;
  sub: string;
}

const HOME: Location = { tab: { kind: "home" }, sub: "dashboard" };

export default function App() {
  const backend = hasBackend();
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [nav, setNav] = useState<{ history: Location[]; pos: number }>({ history: [HOME], pos: 0 });
  const loc = nav.history[nav.pos];

  const refresh = useCallback(() => {
    listDevices().then(setDevices).catch(() => setDevices([]));
  }, []);

  useEffect(() => {
    refresh();
    return onDevices(setDevices);
  }, [refresh]);

  const same = (a: Location, b: Location) => tabKey(a.tab) === tabKey(b.tab) && a.sub === b.sub;
  const go = useCallback((next: Location) => {
    setNav(({ history, pos }) =>
      same(history[pos], next) ? { history, pos } : { history: [...history.slice(0, pos + 1), next], pos: pos + 1 },
    );
  }, []);

  const openTab = (t: Tab) => {
    // Return to the sub-page last used in that tab, as Synapse does.
    const seen = nav.history.slice(0, nav.pos + 1).reverse().find((l) => tabKey(l.tab) === tabKey(t));
    let sub = seen?.sub;
    if (!sub) {
      if (t.kind === "home") sub = "dashboard";
      else if (t.kind === "settings") sub = "general";
      else sub = devices.find((d) => d.id === t.id)?.capabilities.pages[0]?.id ?? "customize";
    }
    go({ tab: t, sub });
  };

  // History entries for unplugged devices are dropped; an open device tab falls back to its neighbour.
  useEffect(() => {
    setNav(({ history, pos }) => {
      const alive = (l: Location) => l.tab.kind !== "device" || devices.some((d) => d.id === (l.tab as { id: string }).id);
      if (history.every(alive)) return { history, pos };
      const kept = history.filter(alive);
      const before = history.slice(0, pos + 1).filter(alive).length;
      return { history: kept.length ? kept : [HOME], pos: Math.max(0, Math.min(before - 1, kept.length - 1)) };
    });
  }, [devices]);

  const activeDevice = loc.tab.kind === "device" ? devices.find((d) => d.id === (loc.tab as { id: string }).id) : undefined;

  const tabs: Tab[] = [{ kind: "home" }, { kind: "settings" }, ...devices.map((d) => ({ kind: "device", id: d.id }) as Tab)];

  let title = "Peripheral Studio";
  let subnav = null;
  let body = null;
  if (loc.tab.kind === "home") {
    subnav = (
      <div className="subnav center">
        <Pills items={HOME_TABS} active={loc.sub as HomeTab} onSelect={(s) => go({ tab: loc.tab, sub: s })} />
      </div>
    );
    const open = (id: string) => openTab({ kind: "device", id });
    body = loc.sub === "devices" ? <DeviceList devices={devices} backend={backend} onOpen={open} />
      : loc.sub === "desk" ? <DeskPage devices={devices} backend={backend} />
      : loc.sub === "shortcuts" ? <GlobalShortcuts />
      : <Dashboard devices={devices} backend={backend} onOpen={open} />;
  } else if (loc.tab.kind === "settings") {
    title = "Settings";
    subnav = (
      <div className="subnav center">
        <Pills items={SETTINGS_TABS} active={loc.sub as SettingsTab} onSelect={(s) => go({ tab: loc.tab, sub: s })} />
      </div>
    );
    body = <Settings tab={loc.sub as SettingsTab} />;
  } else if (activeDevice) {
    title = activeDevice.name;
    subnav = <DeviceSubnav device={activeDevice} page={loc.sub} onPage={(p) => go({ tab: loc.tab, sub: p })} />;
    body = <DevicePage device={activeDevice} page={loc.sub} onPage={(p) => go({ tab: loc.tab, sub: p })} />;
  }

  // Lighting state lives per device tab, above the sub navigation (profiles) and the page.
  const main = (
    <>
      {subnav}
      <main className={`content${(activeDevice?.layout && loc.sub === "studio") || (loc.tab.kind === "home" && loc.sub === "desk") ? " full" : ""}`}>{body}</main>
    </>
  );

  return (
    <div className="app">
      <TabStrip tabs={tabs} active={loc.tab} devices={devices} onSelect={openTab} />
      <NavBar
        title={title}
        canBack={nav.pos > 0}
        canForward={nav.pos < nav.history.length - 1}
        onBack={() => setNav((n) => ({ ...n, pos: Math.max(0, n.pos - 1) }))}
        onForward={() => setNav((n) => ({ ...n, pos: Math.min(n.history.length - 1, n.pos + 1) }))}
        onRefresh={refresh}
        onSettings={() => openTab({ kind: "settings" })}
      />
      {activeDevice?.layout ? <LightingProvider key={activeDevice.id} device={activeDevice}>{main}</LightingProvider> : main}
    </div>
  );
}
