// Types for psfx.mjs (used by the app's TypeScript).
export const FORMAT: string;
export const LIMITS: { sourceChars: number; nodes: number; depth: number; lets: number; params: number; paletteColors: number };
export const INPUTS: string[];
export const FUNCTION_NAMES: string[];
export type ParamInput = number | boolean | string | string[];
export interface Inputs { x: number; y: number; lx: number; ly: number; aspect: number; t: number; i: number; n: number; size_w: number; size_h: number; press: number; hit_x: number; hit_y: number; hit_age: number; level: number }
export interface Program {
  usesKeys: boolean;
  usesAudio: boolean;
  usesTime: boolean;
  /** [r, g, b, a], each 0..1. */
  run(inputs: Inputs): [number, number, number, number];
}
export class PsfxError extends Error {
  line: number;
  detail: string;
}
export function compile(src: string, params?: Record<string, ParamInput>): Program;
export function idleInputs(): Inputs;
export function hsv(h: number, s: number, v: number): [number, number, number];
