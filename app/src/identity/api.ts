// Which connections are one physical device (crates/ps-identity).
import { useCallback, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { hasBackend } from "../backend";
import { useOnPeripherals } from "../buttons/api";
import type { DeviceInfo } from "../types";

export type Conn = DeviceInfo["connection"];
export interface Candidate { uuid: string; name: string; model: string; connections: Conn[]; last_seen: number; present: boolean }
export interface Question { id: string; key: string; uuid: string; name: string; model: string; connection: Conn; vid: number; pid: number; candidates: Candidate[] }
export interface Link { key: string; connection: Conn; vid: number; pid: number; first_seen: number; last_seen: number; by: "first" | "serial" | "owner" }
export interface PhysicalDevice { uuid: string; model: string; kind: string; product: string; name?: string; links: Link[]; title: string; present: string[]; others: Candidate[] }
export interface IdentityState { devices: PhysicalDevice[]; questions: Question[]; open: number; history: { id: string; time: number; change: "link" | "unlink" | "merge"; text: string }[] }
export type Change =
  | { op: "link"; key: string; uuid: string } | { op: "reject"; key: string } | { op: "unlink"; key: string } | { op: "merge"; keep: string; other: string }
  | { op: "undo"; id: string } | { op: "rename"; uuid: string; name: string } | { op: "forget"; key: string };

export const identity = {
  state: () => invoke<IdentityState>("identity_state"),
  change: (change: Change) => invoke<IdentityState>("identity_change", { change }),
  later: (key: string) => invoke<void>("identity_later", { key }),
};

export function useIdentity() {
  const [state, setState] = useState<IdentityState | null>(null);
  const load = useCallback(() => { if (hasBackend()) identity.state().then((s) => setState(s ?? null)).catch(() => {}); }, []);
  useOnPeripherals(load);
  return { state, setState };
}

export const when = (t: number) => (t ? new Date(t * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" }) : "never");
