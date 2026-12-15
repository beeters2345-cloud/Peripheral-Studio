import { Card, FeatureRow, Notice } from "../components/Blocks";
import { Pills } from "../components/Chrome";
import { ChevronDown, More, Profiles } from "../components/Icons";
import { DeviceArt } from "../devices/Illustrations";
import { ProfileBar } from "../lighting/ProfileBar";
import { LightingPage } from "./LightingPage";
import { StudioPage } from "./StudioPage";
import { CONNECTION_LABEL, hex4, type DeviceInfo } from "../types";

/** Groups shown as cards on each page, in Synapse's order. Features not listed fall into "Other". */
const GROUPS: Record<string, { title: string; prefix: string[] }[]> = {
  customize: [{ title: "Key assignment", prefix: ["keys."] }],
  lighting: [{ title: "Lighting", prefix: ["lighting."] }],
  performance: [{ title: "Performance", prefix: ["performance."] }],
  power: [{ title: "Power", prefix: ["power."] }],
  calibration: [{ title: "Calibration", prefix: ["calibration."] }],
};

export function DeviceSubnav({ device, page, onPage }: { device: DeviceInfo; page: string; onPage: (p: string) => void }) {
  return (
    <div className="subnav">
      {device.layout ? <ProfileBar /> : <StaticProfile />}
      <div className="spacer" />
      <Pills items={device.capabilities.pages} active={page} onSelect={onPage} />
      <div className="spacer" />
      <span className="battery">
        {device.battery !== null ? `${device.battery} %` : <span style={{ color: "var(--text-3)" }}>{CONNECTION_LABEL[device.connection]}</span>}
      </span>
    </div>
  );
}

/** Devices without lighting support yet keep the disabled placeholder. */
function StaticProfile() {
  return (
    <>
      <Profiles size={18} color="var(--text-2)" />
      <span className="tooltip" data-tip="Profiles for this device arrive in a later stage. Nothing is saved yet.">
        <button className="dropdown" disabled>
          <span>Default profile</span>
          <ChevronDown size={14} />
        </button>
      </span>
      <span className="tooltip" data-tip="Profile actions for this device arrive in a later stage.">
        <button className="iconbtn" disabled aria-label="Profile actions"><More /></button>
      </span>
    </>
  );
}

export function DevicePage({ device, page, onPage }: { device: DeviceInfo; page: string; onPage: (p: string) => void }) {
  // Chroma Studio fills the window like Razer's; it has no cards below it.
  if (device.layout && page === "studio") return <StudioPage />;
  const editor = device.layout && page === "lighting";
  const features = device.capabilities.features.filter((f) => f.page === page);
  const groups = GROUPS[page] ?? [{ title: page, prefix: [""] }];
  const showArt = !editor && (page === "customize" || page === "lighting");
  return (
    <>
      {device.identity.state !== "confirmed" && (
        <div className="stack">
          <Notice tone={device.identity.state === "mismatch" ? "warn" : "info"}>
            <span><strong>Read-only.</strong> {device.identity.detail} Peripheral Studio sends no configuration commands to this device until its identity is verified.</span>
          </Notice>
        </div>
      )}
      {device.conflicts.length > 0 && (
        <div className="stack">
          <Notice tone="warn">
            <span><strong>{device.conflicts.join(", ")} {device.conflicts.length > 1 ? "are" : "is"} running</strong> and also controls this device. Close it before changing settings here, so the two apps do not overwrite each other.</span>
          </Notice>
        </div>
      )}
      {showArt && (
        <div className="illustration"><DeviceArt device={device} size="page" /></div>
      )}
      {editor && <LightingPage onOpenStudio={() => onPage("studio")} />}
      <div className="stack">
        {groups.map((g) => {
          const list = features.filter((f) => g.prefix.some((p) => f.id.startsWith(p)));
          if (!list.length) return null;
          return (
            <Card key={g.title} title={editor ? "Support status" : g.title}>
              {list.map((f) => <FeatureRow key={f.id} f={f} />)}
            </Card>
          );
        })}
        {page === device.capabilities.pages[device.capabilities.pages.length - 1]?.id && (
          <Card title="Device information">
            <dl className="kv">
              <dt>Model</dt><dd>{device.name}</dd>
              <dt>Firmware</dt><dd>{device.firmware ?? "Not read"}</dd>
              <dt>USB ids</dt><dd>{hex4(device.vid)}:{hex4(device.pid)}</dd>
              <dt>Connection</dt><dd>{CONNECTION_LABEL[device.connection]}</dd>
            </dl>
          </Card>
        )}
      </div>
    </>
  );
}
