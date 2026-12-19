// Types for prompt-generator.mjs (used by the app's TypeScript).
export const UNKNOWN: string;
export interface PromptField { name: string; label: string; hint: string }
export function fieldsOf(template: string): PromptField[];
export function scrub(text: string): string;
export function generatePrompt(template: string, values?: Record<string, string>, includes?: Record<string, string>): string;
export function deviceValues(d: { name: string; vendor: string; kind: string; connection: string; vid: number; pid: number; lighting?: unknown; definition?: string | null; adapter?: string | null }, platform?: string): Record<string, string>;
