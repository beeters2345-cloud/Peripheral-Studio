import type { ReactNode } from "react";
import { win } from "../backend";
import type { DeviceInfo } from "../types";
import { useIndicator } from "./Motion";
import { ChevronLeft, ChevronRight, Close, Community, Gear, KeyboardIcon, Logo, Maximize, Minimize, MouseIcon, MousepadIcon, Refresh } from "./Icons";

export type Tab = { kind: "home" } | { kind: "community" } | { kind: "settings" } | { kind: "device"; id: string };

export const tabKey = (t: Tab) => (t.kind === "device" ? `device:${t.id}` : t.kind);

export function deviceTabLabel(d: DeviceInfo) {
  // Synapse shows the model without the vendor in device tabs ("NAGA PRO").
  return d.name.replace(/^(Razer|AULA)\s+/i, "");
}

export function TabStrip({ tabs, active, devices, onSelect, beta }: {
  tabs: Tab[];
  active: Tab;
  devices: DeviceInfo[];
  onSelect: (t: Tab) => void;
  /** Tooltip of the BETA badge; no badge when absent. */
  beta?: string | null;
}) {
  const ref = useIndicator<HTMLDivElement>(`${tabKey(active)} ${tabs.map(tabKey).join()}`);
  return (
    <div className="tabstrip slides" data-tauri-drag-region ref={ref}>
      {tabs.map((t) => {
        const key = tabKey(t);
        const isActive = key === tabKey(active);
        let icon: ReactNode;
        let label: string;
        if (t.kind === "home") {
          icon = <Logo size={18} />;
          label = "Studio";
        } else if (t.kind === "community") {
          icon = <Community size={18} />;
          label = "Community";
        } else if (t.kind === "settings") {
          icon = <Gear size={18} />;
          label = "Settings";
        } else {
          const d = devices.find((x) => x.id === t.id);
          if (!d) return null;
          icon = d.kind === "mouse" || d.kind === "other" ? <MouseIcon size={18} /> : d.kind === "mousepad" ? <MousepadIcon size={18} /> : <KeyboardIcon size={18} />;
          label = deviceTabLabel(d);
        }
        return (
          <button key={key} className={`apptab${isActive ? " active" : ""}`} onClick={() => onSelect(t)}>
            {icon}
            <span className="label">{label}</span>
          </button>
        );
      })}
      {beta && <span className="beta-badge" title={beta}>{beta.startsWith("Alpha") ? "Alpha" : "Beta"}</span>}
      <div className="drag" data-tauri-drag-region />
      <div className="winctl">
        <button aria-label="Minimize" onClick={() => win.minimize()}><Minimize /></button>
        <button aria-label="Maximize" onClick={() => win.toggleMaximize()}><Maximize /></button>
        <button className="close" aria-label="Close to tray" title="Close to tray: Peripheral Studio keeps running" onClick={() => win.close()}><Close /></button>
      </div>
    </div>
  );
}

export function NavBar({ title, canBack, canForward, onBack, onForward, onRefresh, onSettings, indicator }: {
  title: string;
  canBack: boolean;
  canForward: boolean;
  onBack: () => void;
  onForward: () => void;
  onRefresh: () => void;
  onSettings: () => void;
  indicator?: ReactNode;
}) {
  return (
    <div className="navbar" data-tauri-drag-region>
      <div className="left">
        <button className="iconbtn" aria-label="Back" disabled={!canBack} onClick={onBack}><ChevronLeft /></button>
        <button className="iconbtn" aria-label="Forward" disabled={!canForward} onClick={onForward}><ChevronRight /></button>
        <button className="iconbtn" aria-label="Refresh device list" title="Refresh device list" onClick={onRefresh}><Refresh /></button>
      </div>
      <div className="title" data-tauri-drag-region>{title}</div>
      <div className="right">
        {indicator}
        <button className="iconbtn" aria-label="Settings" title="Settings" onClick={onSettings}><Gear /></button>
      </div>
    </div>
  );
}

export function Pills<T extends string>({ items, active, onSelect }: {
  items: { id: T; label: string }[];
  active: T;
  onSelect: (id: T) => void;
}) {
  const ref = useIndicator<HTMLDivElement>(`${active} ${items.length}`);
  return (
    <div className="pills slides" role="tablist" ref={ref}>
      {items.map((i) => (
        <button key={i.id} role="tab" aria-selected={i.id === active} className={`pill${i.id === active ? " active" : ""}`} onClick={() => onSelect(i.id)}>
          {i.label}
        </button>
      ))}
    </div>
  );
}
