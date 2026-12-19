// Community packages: the package manager's commands (app/src-tauri/src/community.rs) and the
// registry format (community-kit/tools/build-registry.mjs).
import { invoke } from "@tauri-apps/api/core";
import { hasBackend } from "../backend";
import type { Hex, Layer, ScriptValue } from "../lighting/api";

export type Permission = "key-presses" | "audio-capture" | "screen-capture" | "hid-devices" | "network";
export type ContentKind = "device-definition" | "device-layout" | "lighting-effect" | "lighting-profile" | "desk-profile" | string;
export type Level = "official" | "community-verified" | "community" | "experimental" | "unverified" | "revoked";
export type Category = "devices" | "layouts" | "effects" | "profiles" | "integrations";

export interface Manifest {
  apiVersion: number;
  id: string;
  name: string;
  version: string;
  author: { name: string; url?: string };
  description: string;
  license: string;
  minAppVersion: string;
  platforms?: string[];
  devices?: { vid: string; pid: string; name?: string }[];
  permissions?: Permission[];
  dependencies?: Record<string, string>;
  contents: { kind: ContentKind; path: string }[];
  repository?: string;
  tags?: string[];
  previews?: string[];
  changelog?: string;
  knownIssues?: string[];
  testing?: string;
}

export type ParamDef = { id: string; label: string; help?: string } & (
  | { type: "number"; min: number; max: number; step?: number; default: number }
  | { type: "color"; default: Hex }
  | { type: "palette"; default: Hex[] }
  | { type: "toggle"; default: boolean }
  | { type: "choice"; options: { value: number; label: string }[]; default: number }
);

export interface RegistryEffect { path: string; name: string; description: string; source: string; params: ParamDef[] }
export interface ProfileFile { format: 1; name: string; description?: string; scene: { layers: Layer[]; brightness?: number } }
export interface DeskSlot { kind: "keyboard" | "mouse" | "mousepad" | "laptop" | "other"; x: number; y: number; w: number; h: number; label?: string }
export interface DeskFile { format: 1; name: string; description?: string; width: number; height: number; brightness?: number; layers: Layer[]; slots: DeskSlot[] }
export type RegistryProfile = { path: string; name: string; description: string } & ({ kind: "lighting"; data: ProfileFile } | { kind: "desk"; data: DeskFile });

export interface RegistryVersion {
  version: string;
  published: string;
  commit: string;
  manifest: Manifest;
  files: { path: string; sha256: string; size: number; url: string }[];
  effects: RegistryEffect[];
  profiles: RegistryProfile[];
}

export interface RegistryPackage {
  id: string;
  category: Category;
  name: string;
  description: string;
  author: { name: string; url?: string };
  tags: string[];
  latest: string;
  verification: Level;
  note?: string;
  revoked?: string;
  listed: boolean;
  updated: string;
  created: string;
  versions: RegistryVersion[];
}

export interface RegistryIndex { format: string; generated: string; repository: string; commit: string; packages: RegistryPackage[] }

// ---- installed packages (mirrors ps_extensions::store) ----

export interface PackageState { active: string; enabled: boolean; versions: string[]; granted: Permission[]; source: "registry" | "development"; revoked?: string; installed: number; updated: number }
export interface ContentSummary { needs: Permission[]; definitions: string[]; layouts: string[]; effects: string[]; profiles: string[]; desks: string[] }
export interface PackageView { id: string; state: PackageState; manifest: Manifest | null; dir: string; problem: string | null; active: boolean; summary: ContentSummary | null }
export interface EffectEntry { package: string; version: string; path: string; name: string; description: string; params: ParamDef[]; source: string; needs: Permission[] }
export interface ProfileEntry<T> { package: string; version: string; path: string; file: T }
export interface Overview { packages: PackageView[]; effects: EffectEntry[]; profiles: ProfileEntry<ProfileFile>[]; desks: ProfileEntry<DeskFile>[]; problems: string[]; devices: string[]; root: string }

export interface FileIn { path: string; data: number[] }
export interface Expected { path: string; sha256: string; size: number }
export interface InstallRequest { files: FileIn[]; expected?: Expected[]; id?: string; version?: string; approve: Permission[]; source?: "registry" | "development" }
export type InstallError =
  | { kind: "invalid"; problems: string[] }
  | { kind: "needs_permissions"; permissions: Permission[] }
  | { kind: "missing_dependencies"; dependencies: Record<string, string> }
  | { kind: "io"; message: string };

export const installErrorText = (e: unknown): string => {
  const x = e as InstallError | string;
  if (typeof x === "string") return x;
  if (!x || typeof x !== "object" || !("kind" in x)) return String(e);
  switch (x.kind) {
    case "invalid": return x.problems.join(" · ");
    case "needs_permissions": return `Needs your approval for: ${x.permissions.join(", ")}`;
    case "missing_dependencies": return `Needs ${Object.entries(x.dependencies).map(([k, v]) => `${k} ${v}`).join(", ")}`;
    case "io": return x.message;
  }
};

const call = <T,>(cmd: string, args?: Record<string, unknown>) => invoke<T>(cmd, args);

export const community = {
  available: () => hasBackend(),
  overview: () => call<Overview>("community_overview"),
  install: (request: InstallRequest) => call<PackageView>("community_install", { request }),
  check: (files: FileIn[]) => call<{ manifest: Manifest; summary: ContentSummary }>("community_check", { files }),
  readFolder: (path: string) => call<FileIn[]>("community_read_folder", { path }),
  importFolder: (path: string, approve: Permission[]) => call<PackageView>("community_import_folder", { path, approve }),
  setEnabled: (id: string, on: boolean) => call<void>("community_set_enabled", { id, on }),
  activate: (id: string, version: string) => call<void>("community_activate", { id, version }),
  uninstall: (id: string) => call<void>("community_uninstall", { id }),
  setRevoked: (revoked: Record<string, string>) => call<boolean>("community_set_revoked", { revoked }),
  exportTo: (id: string, version: string, to: string) => call<string>("community_export", { id, version, to }),
  writeFolder: (to: string, files: FileIn[]) => call<string>("community_write_folder", { to, files }),
};

export const PERMISSION_TEXT: Record<Permission, { label: string; meaning: string }> = {
  "key-presses": { label: "Key press timing", meaning: "When and where on the board keys are pressed. Never which key, never text." },
  "audio-capture": { label: "Audio level", meaning: "How loud the computer's output is, 0 to 1. Never the audio itself." },
  "screen-capture": { label: "Screen colours", meaning: "Colours of the display, for Ambient Awareness layers." },
  "hid-devices": { label: "Device access", meaning: "Reserved; refused by this version." },
  "network": { label: "Network", meaning: "Reserved; refused by this version." },
};

export const LEVEL_TEXT: Record<Level, string> = {
  official: "Official",
  "community-verified": "Community verified",
  community: "Community",
  experimental: "Experimental",
  unverified: "Unverified",
  revoked: "Revoked",
};

export const scriptValues = (params: ParamDef[]): Record<string, ScriptValue> => Object.fromEntries(params.map((p) => [p.id, p.default]));

const encoder = new TextEncoder();
export const textFile = (path: string, text: string): FileIn => ({ path, data: Array.from(encoder.encode(text)) });
