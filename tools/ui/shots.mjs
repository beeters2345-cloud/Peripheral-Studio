// Visual checks of the interface with simulated devices, in a headless Microsoft Edge (the same
// engine as the app's web view). Needs the demo server: `vite dev` in app/ (nothing reaches a device).
//
//   node tools/ui/shots.mjs --out <folder> [--base http://localhost:1430] [--sizes default|all|1366x768]
//                           [--only <text>] [--demo naga,f75] [--motion standard]
//
// For every page and size it saves a picture and reports what a person would otherwise have to
// look for: controls outside the window, text cut off without an ellipsis, sideways scrolling and
// console errors. Exit code 1 when anything was found.
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { openBrowser, sleep } from "./browser.mjs";

const arg = (n, d) => { const i = process.argv.indexOf(`--${n}`); return i < 0 ? d : process.argv[i + 1]; };
const out = arg("out"), base = arg("base", "http://localhost:1430"), only = arg("only", "");
if (!out) { console.error("--out is needed"); process.exit(2); }
mkdirSync(out, { recursive: true });
// Physical window size and Windows scaling; the page sees size / scaling CSS pixels.
const SIZES = {
  default: [[1920, 1080, 1.5]],
  all: [[1366, 768], [1920, 1080], [2560, 1440], [2560, 1600]].flatMap(([w, h]) => [1, 1.25, 1.5, 1.75].map((s) => [w, h, s])),
};
const wanted = arg("sizes", "default");
const VIEWS = SIZES[wanted] ?? SIZES.all.filter(([w, h]) => `${w}x${h}` === wanted);

// [name, tab, sub tab]
const PAGES = [
  ["dashboard", "STUDIO", "DASHBOARD"], ["devices", "STUDIO", "DEVICES"], ["desk", "STUDIO", "CHROMA STUDIO"], ["shortcuts", "STUDIO", "GLOBAL SHORTCUTS"],
  ["community", "COMMUNITY", "DISCOVER"], ["community-effects", "COMMUNITY", "RGB EFFECTS"], ["community-installed", "COMMUNITY", "INSTALLED"], ["community-create", "COMMUNITY", "CREATE"],
  ["settings", "SETTINGS", "GENERAL"], ["settings-appearance", "SETTINGS", "APPEARANCE"], ["updates", "SETTINGS", "UPDATES"], ["hardware-tests", "SETTINGS", "HARDWARE TESTS"], ["diagnostics", "SETTINGS", "DIAGNOSTICS"], ["about", "SETTINGS", "ABOUT"],
  ["f75-overview", "F75", 0], ["f75-lighting", "F75", "LIGHTING"], ["f75-studio", "F75", "CHROMA STUDIO"], ["f75-power", "F75", "POWER"],
  ["naga-overview", "NAGA PRO", 0], ["naga-lighting", "NAGA PRO", "LIGHTING"], ["naga-studio", "NAGA PRO", "CHROMA STUDIO"], ["naga-calibration", "NAGA PRO", "CALIBRATION"],
  ["tuf-lighting", "TUF", "LIGHTING"], ["tuf-studio", "TUF", "CHROMA STUDIO"],
].filter(([n]) => n.includes(only));

const { cdp, run, errors, close } = await openBrowser();

const OPEN = `async (tab, sub) => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const t = [...document.querySelectorAll(".apptab")].find((b) => b.textContent.trim().toUpperCase().includes(tab));
  if (!t) return "no tab " + tab;
  t.click(); await wait(60);
  const pills = [...document.querySelectorAll(".subnav .pill")];
  const p = typeof sub === "number" ? pills[sub] : pills.find((b) => b.textContent.trim().toUpperCase() === sub);
  if (!p) return "no page " + sub;
  p.click(); await wait(420);
  return "";
}`;
const CHECK = `() => {
  const bad = [], W = innerWidth, H = innerHeight;
  const name = (e) => e.tagName.toLowerCase() + (typeof e.className === "string" && e.className ? "." + e.className.trim().split(/\\s+/).join(".") : "") + " “" + (e.getAttribute("aria-label") || e.textContent || "").trim().slice(0, 40) + "”";
  const scrollsX = (e) => { for (let p = e.parentElement; p; p = p.parentElement) if (/(auto|scroll)/.test(getComputedStyle(p).overflowX) && p.scrollWidth > p.clientWidth + 1) return true; return false; };
  for (const e of document.querySelectorAll("main, .cs-left, .cs-right, .cs-center, .modal, .card"))
    if (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX !== "visible") bad.push("scrolls sideways by " + (e.scrollWidth - e.clientWidth) + ": " + name(e).slice(0, 60));
  for (const e of document.querySelectorAll("button, input, select, h1, h2, h3, h4, p, dd, dt, .title, .name, .sub, .flabel, .fnote, .muted")) {
    const r = e.getBoundingClientRect();
    if (!r.width || !r.height || getComputedStyle(e).visibility === "hidden") continue;
    if (e.matches("input[type=checkbox], input[type=radio]")) continue;
    if ((r.right > W + 1 || r.left < -1) && !scrollsX(e)) bad.push("outside the window: " + name(e));
    const s = getComputedStyle(e);
    if (e.childElementCount === 0 && e.scrollWidth > e.clientWidth + 1 && s.overflowX !== "visible" && s.textOverflow !== "ellipsis" && !e.matches("input, select, textarea")) bad.push("text cut off: " + name(e));
    if (e.matches("button") && e.scrollWidth > e.clientWidth + 2 && s.overflowX === "visible" && !e.querySelector("svg")) bad.push("text wider than its button: " + name(e));
  }
  return [...new Set(bad)].slice(0, 12);
}`;

let found = 0;
await cdp("Runtime.enable");
await cdp("Page.enable");
const motion = arg("motion");
if (motion) await cdp("Page.addScriptToEvaluateOnNewDocument", { source: `localStorage.setItem("ps.motion", '${JSON.stringify({ enabled: motion !== "off", intensity: motion === "off" ? "standard" : motion, followSystem: false })}')` });
for (const [w, h, s = 1] of VIEWS) {
  const label = `${w}x${h}@${Math.round(s * 100)}`;
  await cdp("Emulation.setDeviceMetricsOverride", { width: Math.round(w / s), height: Math.round(h / s), deviceScaleFactor: s, mobile: false });
  await cdp("Page.navigate", { url: `${base}/?demo${arg("demo") ? `=${arg("demo")}` : ""}` });
  for (let i = 0; i < 60; i++) { await sleep(150); if (await run(`!!document.querySelector(".apptab + .apptab + .apptab + .apptab")`)) break; }
  await run(`document.querySelector(".onb button.link")?.click()`);
  for (const [name, tab, sub] of PAGES) {
    errors.length = 0;
    const miss = await run(`(${OPEN})(${JSON.stringify(tab)}, ${JSON.stringify(sub)})`);
    if (miss) { found++; console.log(`${label} ${name}: ${miss}`); continue; }
    const bad = [...(await run(`(${CHECK})()`)), ...errors.map((e) => "console: " + e)];
    const shot = await cdp("Page.captureScreenshot", { format: "png" });
    writeFileSync(join(out, `${name}_${label}.png`), Buffer.from(shot.result.data, "base64"));
    if (bad.length) { found += bad.length; console.log(`${label} ${name}\n  ${bad.join("\n  ")}`); }
  }
}
console.log(`${VIEWS.length * PAGES.length} views, ${found} findings`);
await close();
process.exit(found ? 1 : 0);
