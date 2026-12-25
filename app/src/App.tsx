import { LinkDialog } from "./identity/LinkDialog";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { appInfo, hasBackend, listDevices, onDevices } from "./backend";
import { StartupScreen, useBoot, type BootTask } from "./components/Startup";
import { api } from "./lighting/api";
import { NavBar, Pills, TabStrip, tabKey, type Tab } from "./components/Chrome";
import { DeskPage } from "./desk/DeskPage";
import { LightingProvider } from "./lighting/state";
import { DevicePage, DeviceSubnav } from "./pages/Device";
import { Dashboard, DeviceList, GlobalShortcuts, HOME_TABS, type HomeTab } from "./pages/Home";
import { Settings, SETTINGS_TABS, type SettingsTab } from "./pages/Settings";
import type { DeviceInfo } from "./types";
import { UpdateIndicator, UpdatesProvider } from "./updates/UpdateUI";
import { Onboarding } from "./components/Onboarding";
import { onNavigate, shell } from "./shell";
import { CommunityPage, COMMUNITY_TABS, type CommunityTab } from "./community/CommunityPage";
import { CommunityProvider } from "./community/state";

interface Location {
  tab: Tab;
  sub: string;
}

const HOME: Location = { tab: { kind: "home" }, sub: "dashboard" };

/** Where a page sits in the navigation, left to right: pages enter from the side they are on. */
function orderOf(l: Location, tabs: Tab[], device?: DeviceInfo) {
  const subs: { id: string }[] = l.tab.kind === "home" ? HOME_TABS : l.tab.kind === "community" ? COMMUNITY_TABS : l.tab.kind === "settings" ? SETTINGS_TABS : device?.capabilities.pages ?? [];
  return tabs.findIndex((t) => tabKey(t) === tabKey(l.tab)) * 100 + subs.findIndex((s) => s.id === l.sub);
}

export default function App() {
  const backend = hasBackend();
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [nav, setNav] = useState<{ history: Location[]; pos: number }>({ history: [HOME], pos: 0 });
  const loc = nav.history[nav.pos];

  const refresh = useCallback(() => {
    listDevices().then(setDevices).catch(() => setDevices([]));
  }, []);

  // Start-up: the real first contacts with the core, reported as they happen.
  const [attempt, setAttempt] = useState(0);
  // Tooltip of the title bar's BETA badge, or null: a beta build, or a beta operating system.
  const [beta, setBeta] = useState<string | null>(null);
  const bootTasks = useMemo<BootTask[]>(() => backend ? [
    { id: "core", label: "Connecting to the Peripheral Studio core", run: async () => { const i = await appInfo(); setBeta(/-alpha\b/i.test(i?.version ?? "")
        ? `Alpha release ${i!.version}: experimental, may be unstable. Settings › Updates › Release channel chooses Stable or Latest Release.`
        : i?.version?.includes("-")
        ? `Beta release ${i.version}: a preview that may contain bugs. Settings › Updates › Release channel chooses Stable or Latest Release.`
        : i?.beta_platform ? "Support for this operating system is a beta: some features are unavailable and device support is not yet verified on hardware" : null); return i ? `Version ${i.version}${i.beta_platform ? ` (${i.platform === "macos" ? "macOS" : "Linux"} beta)` : ""}` : undefined; } },
    { id: "devices", label: "Detecting connected devices", run: async () => {
      const list = await listDevices();
      setDevices(list);
      return list.length ? `${list.length} peripheral${list.length === 1 ? "" : "s"} found` : "No peripherals connected";
    } },
    { id: "settings", label: "Loading lighting settings and permissions", optional: true, run: async () => { await api.settings(); } },
  ] : [], [backend]);
  const boot = useBoot(bootTasks, attempt);
  // The screen appears only if start-up is slow enough to notice; a fast start goes straight in.
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (boot.done) return;
    const id = window.setTimeout(() => setSlow(true), 250);
    return () => window.clearTimeout(id);
  }, [boot.done, attempt]);

  useEffect(() => onDevices(setDevices), []);
  // The page slept while the window was hidden: catch up on devices when it is shown again.
  useEffect(() => {
    const onShow = () => { if (document.visibilityState === "visible") refresh(); };
    document.addEventListener("visibilitychange", onShow);
    return () => document.removeEventListener("visibilitychange", onShow);
  }, [refresh]);

  // First-run guide: once, on a new installation (never after updates or for existing settings).
  const [guide, setGuide] = useState(false);
  useEffect(() => {
    if (!backend || !boot.done || boot.failed) return;
    shell.state().then((s) => setGuide(!s.prefs.onboarded)).catch(() => {});
  }, [backend, boot.done, boot.failed]);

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
      else if (t.kind === "community") sub = "discover";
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

  // The tray's Settings item (or a second start with --settings) opens a Settings page.
  useEffect(() => onNavigate((page) => go({ tab: { kind: "settings" }, sub: page === "updates" ? "updates" : "general" })), [go]);

  const activeDevice = loc.tab.kind === "device" ? devices.find((d) => d.id === (loc.tab as { id: string }).id) : undefined;

  const tabs: Tab[] = [{ kind: "home" }, { kind: "community" }, { kind: "settings" }, ...devices.map((d) => ({ kind: "device", id: d.id }) as Tab)];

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
  } else if (loc.tab.kind === "community") {
    title = "Community";
    subnav = (
      <div className="subnav center">
        <Pills items={COMMUNITY_TABS} active={loc.sub as CommunityTab} onSelect={(s) => go({ tab: loc.tab, sub: s })} />
      </div>
    );
    body = <CommunityPage tab={loc.sub as CommunityTab} devices={devices} onTab={(s) => go({ tab: loc.tab, sub: s })} />;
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

  const booting = backend && !boot.done;
  if (booting) {
    subnav = null;
    body = slow || boot.failed ? <StartupScreen steps={boot.steps} failed={boot.failed} since={boot.since} onRetry={() => setAttempt((a) => a + 1)} /> : null;
  }

  // Lighting state lives per device tab, above the sub navigation (profiles) and the page.
  // Keyed by location: each page starts at its top and enters with a short transition.
  const full = !booting && ((activeDevice?.layout && loc.sub === "studio") || (loc.tab.kind === "home" && loc.sub === "desk"));
  // The backdrop stays put behind the pages, so changing page never flashes it.
  const place = orderOf(loc, tabs, activeDevice);
  const came = useRef({ key: "", place, dir: 0 });
  const pageKey = booting ? "boot" : `${tabKey(loc.tab)}/${loc.sub}`;
  if (came.current.key !== pageKey) came.current = { key: pageKey, place, dir: came.current.key ? Math.sign(place - came.current.place) : 0 };
  const main = (
    <>
      {subnav}
      <div className={`stage${full ? " full" : ""}`}>
        <main key={pageKey} className={`content page-enter${full ? " full" : ""}`} style={{ ["--dir" as string]: came.current.dir }}>{body}</main>
      </div>
    </>
  );

  return (
    <UpdatesProvider ready={backend && boot.done && !boot.failed}>
    <CommunityProvider>
    <div className="app">
      <TabStrip tabs={tabs} active={loc.tab} devices={devices} onSelect={openTab} beta={beta} />
      <NavBar
        title={title}
        canBack={nav.pos > 0}
        canForward={nav.pos < nav.history.length - 1}
        onBack={() => setNav((n) => ({ ...n, pos: Math.max(0, n.pos - 1) }))}
        onForward={() => setNav((n) => ({ ...n, pos: Math.min(n.history.length - 1, n.pos + 1) }))}
        onRefresh={refresh}
        onSettings={() => openTab({ kind: "settings" })}
        indicator={<UpdateIndicator onOpen={() => go({ tab: { kind: "settings" }, sub: "updates" })} />}
      />
      {activeDevice?.layout ? <LightingProvider key={activeDevice.id} device={activeDevice}>{main}</LightingProvider> : main}
      {backend && boot.done && !boot.failed && !guide && <LinkDialog devices={devices} />}
      {guide && <Onboarding devices={devices} onDone={() => setGuide(false)} onOpenHardwareTests={() => go({ tab: { kind: "settings" }, sub: "hardware" })} />}
    </div>
    </CommunityProvider>
    </UpdatesProvider>
  );
}
