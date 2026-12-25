import { Card, FeatureRow, Notice } from "../components/Blocks";
import { Pills } from "../components/Chrome";
import { ChevronDown, More, Profiles } from "../components/Icons";
import { DeviceArt } from "../devices/Illustrations";
import { ProfileBar } from "../lighting/ProfileBar";
import { AdaptiveCard } from "../lighting/AdaptiveCard";
import { CalibrationCard } from "../lighting/CalibrationCard";
import { isMouse } from "../devices/DeviceCanvas";
import { LightingPage, MessageLine } from "./LightingPage";
import { StudioPage } from "./StudioPage";
import { ArrangementChooser, ModelChooser, PerformanceCard, TwinChooser } from "../devices/PerformanceCard";
import { CustomizePage } from "../buttons/CustomizePage";
import { SettingsCards } from "../buttons/SettingsCards";
import { ConnectionsPage } from "../identity/ConnectionsPage";
import { CONNECTION_LABEL, hex4, layoutKnowledge, type DeviceInfo } from "../types";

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
      {/* CUSTOMIZE has button profiles of its own; the lighting profile would only confuse there. */}
      {page === "customize" && device.physical ? null : device.layout ? <ProfileBar /> : <StaticProfile />}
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
      <span className="tooltip" data-tip="This device has no profiles, because Peripheral Studio does not control it.">
        <button className="dropdown" disabled>
          <span>Default profile</span>
          <ChevronDown size={14} />
        </button>
      </span>
      <span className="tooltip" data-tip="There are no profile actions for this device.">
        <button className="iconbtn" disabled aria-label="Profile actions"><More /></button>
      </span>
    </>
  );
}

export function DevicePage({ device, page, onPage }: { device: DeviceInfo; page: string; onPage: (p: string) => void }) {
  // Chroma Studio fills the window like Razer's; it has no cards below it.
  if (device.layout && page === "studio") return <StudioPage />;
  const known = layoutKnowledge(device);
  const editor = device.layout && page === "lighting";
  const features = device.capabilities.features.filter((f) => f.page === page);
  const groups = GROUPS[page] ?? [{ title: page, prefix: [""] }];
  // Mice whose button commands are known have an editor instead of the list of what is missing.
  const remap = page === "customize" && !!device.physical && features.some((f) => f.id === "keys.remap");
  const stages = features.some((f) => f.id === "performance.dpi_stages");
  const showArt = !editor && !remap && (page === "customize" || page === "lighting" || page === "about");
  // Database-driven Razer mice read and set DPI and polling here (the Naga Pro and F75 have their
  // own adapters, whose performance controls are not built yet).
  const dbMouse = !!device.definition && device.definition === device.adapter && device.vendor === "Razer" && device.adapter !== "razer-naga-pro";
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
      {(device.alternatives?.length ?? 0) > 0 && <div className="stack"><ModelChooser device={device} /></div>}
      {(device.layout?.variants?.length ?? 0) > 1 && (editor || page === "about") && <div className="stack"><ArrangementChooser device={device} /></div>}
      {device.twin && <div className="stack"><TwinChooser device={device} /></div>}
      {remap && <CustomizePage key={device.physical} device={device} />}
      {page === "connections" && <ConnectionsPage key={device.physical} device={device} />}
      {(page === "performance" || page === "power") && device.physical && features.some((f) => /^(performance\.(dpi_stages|polling)|power\.(sleep|low_battery))$/.test(f.id)) && <div className="stack"><SettingsCards key={`${device.physical}/${page}`} device={device} page={page} /></div>}
      {page === "performance" && dbMouse && !stages && device.identity.state === "confirmed" && <div className="stack"><PerformanceCard device={device} /></div>}
      {showArt && (
        <div className="illustration"><DeviceArt device={device} size="page" /></div>
      )}
      {device.layout && device.lighting && device.lighting.kind !== "monochrome" && page === "calibration" && (
        <div className="stack">
          <MessageLine />
          <CalibrationCard />
          {isMouse(device) && <AdaptiveCard />}
        </div>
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
              {known && <><dt>Drawing</dt><dd>{known.drawing}</dd><dt>Light positions</dt><dd>{known.lights}</dd></>}
            </dl>
          </Card>
        )}
      </div>
    </>
  );
}
