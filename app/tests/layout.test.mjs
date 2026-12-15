// Layout regression tests (run: `node --test app/tests`). No dependencies.
//
// Chroma Studio could move most of the interface out of the window with no way back. Each root
// cause is pinned here as a rule the stylesheet must keep. The behaviour itself is checked in the
// browser by src/dev/layoutProbe.ts (`await layoutProbe()` in the `?demo` build), which focuses
// every control on a page and verifies nothing that should stay put scrolls or leaves the window.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, "..", "src");
const css = readFileSync(join(src, "styles", "app.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** Every declaration block for an exact selector (as written in a selector list), outside media queries last wins. */
function decls(selector) {
  const out = {};
  const top = css.replace(/@media[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, "");
  for (const m of top.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const sels = m[1].split(",").map((s) => s.trim());
    if (!sels.includes(selector)) continue;
    for (const d of m[2].split(";")) {
      const i = d.indexOf(":");
      if (i > 0) out[d.slice(0, i).trim()] = d.slice(i + 1).trim();
    }
  }
  return out;
}

test("containers that must not scroll clip instead of hiding (hidden can still be scrolled by focus)", () => {
  for (const sel of [".app", ".content.full", ".cs-view"]) {
    assert.equal(decls(sel).overflow, "clip", `${sel} needs overflow: clip`);
  }
});

test("the page area can shrink below its content", () => {
  assert.equal(decls(".content")["min-height"], "0", ".content needs min-height: 0 (a clipped flex item otherwise grows to its content)");
  for (const sel of [".tabstrip", ".navbar", ".subnav"]) assert.equal(decls(sel).flex, "none", `${sel} must keep its height`);
});

test("the studio grid row is the available height and the panels scroll themselves", () => {
  assert.equal(decls(".cs")["grid-template-rows"], "minmax(0, 1fr)");
  for (const sel of [".cs-left", ".cs-right", ".cs-center"]) {
    const d = decls(sel);
    assert.equal(d["overflow-y"], "auto", `${sel} scrolls when its controls do not fit`);
  }
});

test("the sub-navigation never scrolls vertically", () => {
  assert.equal(decls(".subnav")["overflow-y"], "hidden");
});

test("hidden form inputs have a positioned ancestor inside their panel", () => {
  for (const sel of [".check", ".toggle", ".app"]) assert.equal(decls(sel).position, "relative", `${sel} must be position: relative`);
});

test("menus are portaled out of clipping containers", () => {
  // Every menu or dropdown panel is rendered through components/Popover.tsx (fixed position in
  // <body>), never as an absolutely positioned child of a scrolling or clipping container.
  const files = [];
  const walk = (d) => readdirSync(d, { withFileTypes: true }).forEach((e) => {
    const p = join(d, e.name);
    if (e.isDirectory()) walk(p);
    else if (/\.tsx$/.test(e.name) && !/Popover\.tsx$/.test(e.name)) files.push(p);
  });
  walk(src);
  const offenders = files.filter((f) => /<(div|ul|nav|section)\b[^>]*className="menu(?![-\w])/.test(readFileSync(f, "utf8")));
  assert.deepEqual(offenders, [], `menus outside Popover: ${offenders.join(", ")}`);
});
