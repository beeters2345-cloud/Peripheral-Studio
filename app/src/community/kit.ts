// The AI prompt library and generator from the shared community kit (community-kit/), bundled
// into the app so the prompt generator works offline and needs no AI service.
import { deviceValues, fieldsOf, generatePrompt, type PromptField } from "../../../community-kit/prompt-generator.mjs";
import { features } from "./registry";

const raw = import.meta.glob("../../../community-kit/prompts/*.md", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const byName = Object.fromEntries(Object.entries(raw).map(([k, v]) => [k.split("/").pop()!, v]));
const includes = Object.fromEntries(Object.entries(byName).filter(([k]) => k.startsWith("_")));

export interface PromptKind { id: string; label: string; file: string; template: string; fields: PromptField[]; summary: string; docs?: string; example?: string; folder?: string }

const CAT_FOR: Record<string, string> = { "device-compatibility": "devices", "rgb-effect": "effects", "device-layout": "layouts", "lighting-profile": "profiles", integration: "integrations" };

export const PROMPTS: PromptKind[] = features.prompts.map((p) => {
  const file = p.file.split("/").pop()!;
  const template = byName[file] ?? "";
  const cat = features.categories.find((c) => c.id === CAT_FOR[p.id]);
  return { id: p.id, label: p.label, file: p.file, template, fields: fieldsOf(template), summary: p.summary, docs: cat?.docs ?? undefined, example: cat?.example ?? undefined, folder: cat?.folder ?? undefined };
});

export const makePrompt = (kind: PromptKind, values: Record<string, string>) => generatePrompt(kind.template, values, includes);
export { deviceValues };
