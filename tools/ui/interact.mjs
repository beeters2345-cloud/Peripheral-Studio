// Interaction checks of the interface with simulated devices (headless Edge, demo server on 1430):
// animations that can be interrupted, menus, dialogs, the motion settings and their persistence.
//
//   node tools/ui/interact.mjs [--base http://localhost:1430]
import { openBrowser, sleep } from "./browser.mjs";

const i = process.argv.indexOf("--base"), base = i < 0 ? "http://localhost:1430" : process.argv[i + 1];
const { cdp, run, errors, close } = await openBrowser();
await cdp("Runtime.enable");
await cdp("Page.enable");
await cdp("Emulation.setDeviceMetricsOverride", { width: 1280, height: 720, deviceScaleFactor: 1, mobile: false });
await cdp("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "no-preference" }] });
await cdp("Page.addScriptToEvaluateOnNewDocument", { source: `
  window.$ = (s, t) => { const l = [...document.querySelectorAll(s)]; return t == null ? l[0] : l.find((e) => e.textContent.trim().toUpperCase().includes(t.toUpperCase())); };
  window.go = async (tab, sub) => { $(".apptab", tab).click(); await rest(50); if (sub) $(".pill", sub).click(); await rest(400); };
  window.rest = (ms) => new Promise((r) => setTimeout(r, ms));` });
const load = async () => {
  await cdp("Page.navigate", { url: `${base}/?demo` });
  for (let n = 0; n < 60; n++) { await sleep(120); if (await run(`document.querySelectorAll(".apptab").length > 3`)) break; }
  await run(`$(".onb button.link")?.click()`);
  await sleep(400);
};
const key = async (k, code = k) => { for (const type of ["keyDown", "keyUp"]) await cdp("Input.dispatchKeyEvent", { type, key: k, code, windowsVirtualKeyCode: { Escape: 27, Enter: 13, ArrowDown: 40, Tab: 9, " ": 32 }[k] }); };
let failed = 0;
const check = async (name, js, want = true) => {
  let got;
  try { got = await run(`(async () => { ${js} })()`); } catch (e) { got = String(e).slice(0, 200); }
  const ok = JSON.stringify(got) === JSON.stringify(want);
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : `: ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`}`);
};

await load();
await check("quick page changes end on the last page", `const n = ["DEVICES", "CHROMA", "GLOBAL", "DASHBOARD", "DEVICES"]; for (let r = 0; r < 6; r++) for (const p of n) { $(".pill", p).click(); await rest(12); }
  await rest(500); return [$(".pill.active").textContent, document.querySelectorAll("main").length, getComputedStyle($("main")).opacity, getComputedStyle($("main")).transform];`, ["Devices", 1, "1", "none"]);
await check("the highlight sits on the chosen tab", `const b = $(".pills"), a = $(".pill.active"), s = getComputedStyle(b); return [parseInt(s.getPropertyValue("--ix")) === a.offsetLeft, parseInt(s.getPropertyValue("--iw")) === a.offsetWidth];`, [true, true]);
await check("a page enters from its side", `$(".pill", "DASHBOARD").click(); await rest(20); const left = $("main").style.getPropertyValue("--dir"); await rest(300); $(".pill", "DEVICES").click(); await rest(20); return [left, $("main").style.getPropertyValue("--dir")];`, ["-1", "1"]);
await check("the backdrop does not fade with the page", `return $(".stage").getAnimations().length;`, 0);
await check("section closes and reopens halfway", `await go("STUDIO", "DASHBOARD"); const h = $(".section-head"); const full = $(".grid").parentElement.offsetHeight; h.click(); await rest(80); const mid = $(".grid").parentElement.offsetHeight; h.click(); await rest(500);
  const open = $(".grid").parentElement.offsetHeight; h.click(); await rest(500); const gone = !$(".grid"); h.click(); await rest(400); return [mid > 0 && mid < full, open === full, gone, !!$(".grid")];`, [true, true, true, true]);

await check("dropdown opens at the chosen item", `await go("F75", "CHROMA"); $(".select-btn").focus(); $(".select-btn").click(); await rest(250); return [!!$(".select-list"), $(".select-btn").getAttribute("aria-expanded"), document.querySelectorAll(".select-list [aria-selected=true]").length];`, [true, "true", 1]);
await key("ArrowDown"); await key("ArrowDown");
await check("arrow keys move in it", `return [...document.querySelectorAll(".select-list .menu-item")].findIndex((e) => e.classList.contains("at"));`, 2);
await key("Escape");
await check("Escape closes it; its copy fades out and goes", `const now = !!document.querySelector("body > .popover"); await rest(30); const copy = document.querySelectorAll(".leaving > *").length; await rest(300); return [now, copy <= 1, document.querySelectorAll(".leaving > *").length];`, [false, true, 0]);
await check("a list inside a colour panel does not close it", `const b = $(".select.compact .select-btn"); b.scrollIntoView(); b.click(); await rest(200); const it = $(".select-list .menu-item", "FIRE") ?? document.querySelectorAll(".select-list .menu-item")[2]; it.click(); await rest(250); return [!!$(".select-list"), document.querySelectorAll(".grad-stop").length > 0];`, [false, true]);
await check("menus opened quickly leave nothing behind", `for (let n = 0; n < 12; n++) { $("[aria-label='Profile actions']").click(); await rest(15); } await rest(400); return [document.querySelectorAll(".popover").length, document.querySelectorAll(".leaving > *").length];`, [0, 0]);
await check("dialog leaves and gives input back at once", `$("[aria-label='Profile actions']").click(); await rest(60); $(".menu-item", "RENAME").click(); await rest(250); const was = !!$(".modal"); $(".modal .btn", "CANCEL").click(); await rest(20);
  const under = document.elementFromPoint(640, 360); const free = !under.closest(".modal-back"); await rest(300); return [was, free, !!$(".modal-back")];`, [true, true, false]);
await check("layers slide to their places", `document.querySelectorAll(".cs-addbtn")[0].click(); await rest(20); const n = [...document.querySelectorAll(".cs-row")].some((r) => r.getAnimations().length); await rest(400); return [n, [...document.querySelectorAll(".cs-row")].every((r) => getComputedStyle(r).transform === "none")];`, [true, true]);
await check("studio shortcuts ignore typing in a list", `const p = () => document.querySelector("[title^='Play'], [title^='Pause']").title; const a = p(); $(".select-btn").focus(); $(".select-btn").dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true })); await rest(50); const b = p(); $(".select-btn").click(); await rest(50); return a === b;`);

await check("mouse zones answer the pointer", `await go("NAGA", "CHROMA"); const z = $(".mousecanvas .zone"); z.dispatchEvent(new PointerEvent("pointerover", { bubbles: true })); await rest(200); return document.querySelectorAll(".ring.over").length;`, 1);

await check("a shortcut is recorded from the keys pressed", `await go("STUDIO", "GLOBAL"); const f = $(".shortcut"); f.click(); await rest(60); const say = f.textContent;
  const k = (code, key, m) => window.dispatchEvent(new KeyboardEvent("keydown", { code, key, bubbles: true, cancelable: true, ...m })); k("ControlLeft", "Control", { ctrlKey: true }); await rest(30); const held = $(".shortcut").textContent;
  k("KeyP", "p", { ctrlKey: true, altKey: true }); await rest(80); return [say, held, $(".shortcut").textContent];`, ["Press the keys", "Ctrl+…", "CtrlAltP"]);
await check("a shortcut can be removed", `$("[aria-label^='Remove the shortcut']").click(); await rest(60); return $(".shortcut").textContent;`, "Not set");
await check("Minimal, Enhanced and Off apply at once", `await go("SETTINGS", "APPEARANCE"); const l = () => document.documentElement.dataset.motion; const r = [l()]; for (const t of ["MINIMAL", "ENHANCED"]) { $(".segmented button", t).click(); r.push(l()); } $(".card .toggle input").click(); r.push(l()); await rest(50); r.push(!!$(".segmented")); return r;`, ["standard", "minimal", "enhanced", "off", false]);
await check("with animations off nothing animates and everything works", `let n = 0; for (const p of ["GENERAL", "UPDATES", "ABOUT", "APPEARANCE"]) { $(".pill", p).click(); await rest(20); n += document.getAnimations().filter((a) => a.effect.getTiming().duration > 0 && a.playState === "running").length; } return [n, $(".pill.active").textContent];`, [0, "Appearance"]);
await load();
await check("the choice survives a restart", `return [document.documentElement.dataset.motion, JSON.parse(localStorage.getItem("ps.motion")).intensity];`, ["off", "enhanced"]);
await run(`localStorage.setItem("ps.motion", "reduced")`); await load();
await check("the old setting is carried over", `return document.documentElement.dataset.motion;`, "minimal");
await run(`localStorage.setItem("ps.motion", "{broken")`); await load();
await check("a damaged setting falls back to the default", `return document.documentElement.dataset.motion;`, "standard");
await cdp("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
await check("Windows' reduced motion is followed at once", `await rest(100); return document.documentElement.dataset.motion;`, "minimal");
await check("at rest, nothing runs", `await go("STUDIO", "DASHBOARD"); await rest(500); return document.getAnimations().filter((a) => a.playState === "running").length;`, 0);
if (errors.length) { failed++; console.log("console errors:\n  " + [...new Set(errors)].join("\n  ")); }
console.log(failed ? `${failed} failed` : "all passed");
await close();
process.exit(failed ? 1 : 0);
