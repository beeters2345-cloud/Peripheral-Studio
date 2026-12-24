// Pictures of every installer screen from its preview (nothing is installed).
//   npx vite --config vite.installer.config.ts --open false      (in app/)
//   node tools/ui/installer.mjs <folder>
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { openBrowser, sleep } from "./browser.mjs";

const out = process.argv[2] ?? "installer-shots";
mkdirSync(out, { recursive: true });
const b = await openBrowser();
await b.cdp("Runtime.enable");
let bad = 0;
const size = (w, h, s) => b.cdp("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: s, mobile: false });
const open = async (q) => { await b.cdp("Page.navigate", { url: `http://localhost:1421/installer.html${q}` }); await sleep(900); };
const click = async (label) => { if (!(await b.run(`(()=>{const x=[...document.querySelectorAll("button")].find(e=>e.textContent.trim().startsWith(${JSON.stringify(label)}));x?.click();return !!x})()`))) { bad++; console.log(`no button ${label}`); } await sleep(450); };
const shot = async (name) => {
  const cut = await b.run(`[...document.querySelectorAll(".inst *")].filter(e=>e.scrollWidth>e.clientWidth+1&&getComputedStyle(e).overflowX==="visible"&&e.clientWidth>0&&getComputedStyle(e).display!=="inline").map(e=>e.className||e.tagName).slice(0,4)`);
  const low = await b.run(`[...document.querySelectorAll(".inst-foot")].some(e=>e.getBoundingClientRect().bottom>innerHeight+1)`);
  if (cut.length || low) { bad++; console.log(name, cut.join(", "), low ? "buttons below the window" : ""); }
  const r = await b.cdp("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(out, `${name}.png`), Buffer.from(r.result.data, "base64"));
};
await size(720, 500, 1.5);
await open(""); await sleep(3000); // the first load compiles the page
await open(""); await shot("1-welcome");
await click("Next"); await shot("2-location");
await click("Next"); await shot("3-options");
await click("Install"); await shot("4-progress"); await sleep(6500); await shot("5-done");
await open("?existing"); await shot("6-maintenance");
await open("?uninstall"); await shot("7-uninstall");
await open("?fail"); await click("Next"); await click("Next"); await click("Install"); await sleep(4500); await shot("8-failed");
if (b.errors.length) { bad += b.errors.length; console.log(b.errors.join("\n")); }
await b.close();
console.log(bad ? `${bad} findings` : "all screens fine");
process.exit(bad ? 1 : 0);
