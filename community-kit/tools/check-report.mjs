// Checks compatibility reports: the format, anything that could identify the sender, and that the
// outcome follows from the answers. The same rules as `ps_extensions::compat` in the app, so a
// report the app saved always passes. Works offline and sends nothing.
//
//   node community-kit/tools/check-report.mjs report.json […]        one line per report
//   node community-kit/tools/check-report.mjs --summary reports/      what a folder of reports supports
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const COLOURS = ["red", "green", "blue", "white"];
const isObject = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
const only = (o, keys) => Object.keys(o).filter((k) => !keys.includes(k));

export function outcome(device, answers) {
  const lights = new Set(), colours = new Set();
  let dark = false, returned = false;
  for (const a of answers) {
    if (a.step === "dark" && a.ok) dark = true;
    else if (a.step === "light" && a.seen === "this") lights.add(a.led);
    else if (a.step === "colour" && a.seen === a.sent) colours.add(a.sent);
    else if (a.step === "returned" && a.seen !== "no") returned = true;
    else return "problem";
  }
  if (!(dark && returned && colours.size === 4 && lights.size)) return "incomplete";
  return lights.size >= device.lights ? "full_map" : "first_light";
}

const ANSWERS = {
  dark: (a) => typeof a.ok === "boolean" && !only(a, ["step", "ok"]).length,
  light: (a) => Number.isInteger(a.led) && a.led >= 0 && typeof a.key === "string" && ["this", "another", "nothing", "several"].includes(a.seen) && !only(a, ["step", "led", "key", "seen"]).length,
  colour: (a) => COLOURS.includes(a.sent) && [...COLOURS, "other"].includes(a.seen) && !only(a, ["step", "sent", "seen"]).length,
  returned: (a) => ["yes", "after_replug", "no"].includes(a.seen) && !only(a, ["step", "seen"]).length,
};

export function problems(text) {
  if (Buffer.byteLength(text) > 256 * 1024) return ["The report is too large."];
  let r;
  try { r = JSON.parse(text); } catch { return ["Not a JSON file."]; }
  if (!isObject(r) || !isObject(r.device) || !Array.isArray(r.answers)) return ["Not a compatibility report."];
  const p = [];
  const extra = [...only(r, ["format", "appVersion", "platform", "date", "device", "answers", "notes", "outcome"]),
    ...only(r.device, ["name", "definition", "driver", "usb", "connection", "firmware", "interfaces", "arrangement", "lights"])];
  if (extra.length) p.push(`Unknown fields: ${extra.join(", ")}.`);
  if (r.format !== "peripheral-studio-compat/1") p.push("The format is not known.");
  if (typeof r.appVersion !== "string") p.push("The app version is missing.");
  if (!["windows", "linux", "macos"].includes(r.platform)) p.push("The platform is not known.");
  if (!/^\d{4}-\d{2}-\d{2}$/.test(r.date)) p.push("The date is not YYYY-MM-DD.");
  const d = r.device;
  if (!/^[0-9a-f]{4}:[0-9a-f]{4}$/i.test(d.usb)) p.push("The USB ids are not VVVV:PPPP.");
  if (!["wired", "receiver", "bluetooth"].includes(d.connection)) p.push("The connection is not known.");
  if (typeof d.name !== "string" || typeof d.driver !== "string" || !Number.isInteger(d.lights) || d.lights < 0) p.push("The device is not described completely.");
  for (const k of ["definition", "firmware", "arrangement"]) if (k in d && typeof d[k] !== "string") p.push(`${k} is not text.`);
  if ("interfaces" in d && !(Array.isArray(d.interfaces) && d.interfaces.every((x) => typeof x === "string"))) p.push("The interfaces are not a list of texts.");
  if (!r.answers.length || r.answers.length > 2000) p.push("The report has no answers, or too many.");
  if (!r.answers.every((a) => isObject(a) && Object.hasOwn(ANSWERS, a.step) && ANSWERS[a.step](a))) p.push("An answer is not valid.");
  const notes = r.notes ?? "";
  if (typeof notes !== "string" || [...notes].length > 1000) p.push("The notes are not text, or too long.");
  const flat = JSON.stringify(r).toLowerCase();
  if (["\\\\users\\\\", "/home/", "/users/", "\\\\?\\\\", "vid_", "hid#"].some((x) => flat.includes(x)) || String(notes).includes("@")) {
    p.push("The report contains a path, a device instance or an address. Remove it from the notes.");
  }
  if (!p.length && r.outcome !== outcome(d, r.answers)) p.push("The outcome does not follow from the answers.");
  return p;
}

/** Groups valid reports by model, connection and arrangement. Never a status: people decide that. */
export function summarise(reports) {
  const by = new Map();
  for (const r of reports) {
    const d = r.device;
    const key = [d.definition ?? d.driver, d.usb.toUpperCase(), d.connection, d.arrangement ?? ""].join(" ").trim();
    const e = by.get(key) ?? { problem: 0, incomplete: 0, first_light: 0, full_map: 0 };
    e[r.outcome]++;
    by.set(key, e);
  }
  return [...by].sort(([a], [b]) => a.localeCompare(b)).map(([model, e]) => ({ model, ...e,
    readyForReview: e.problem === 0 && e.full_map >= 1 && e.full_map + e.first_light >= 2 }));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const summary = args[0] === "--summary";
  const files = summary ? readdirSync(args[1], { recursive: true }).map((f) => join(args[1], String(f))).filter((f) => f.endsWith(".json") && statSync(f).isFile()) : args;
  if (!files.length) { console.error("Name at least one report."); process.exit(2); }
  let bad = 0;
  const good = [];
  for (const f of files) {
    const text = readFileSync(f, "utf8");
    const p = problems(text);
    if (p.length) { bad++; console.log(`✗ ${f}: ${p.join(" ")}`); } else { const r = JSON.parse(text); good.push(r); if (!summary) console.log(`✓ ${f}: ${r.device.name}, ${r.outcome}`); }
  }
  if (summary) console.table(summarise(good));
  process.exit(bad ? 1 : 0);
}
