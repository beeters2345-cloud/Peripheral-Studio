// The button editor's catalogue and drawings against the real registry
// (src/dev/mice.generated.json, written by `cargo run -p ps-remap --example models_json`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { actionText, catalogue, categoryOf, KEYS, keyText, MOD_CODES, sameAction } from "../src/buttons/actions.ts";

const read = (p) => readFileSync(new URL(p, import.meta.url), "utf8");
const mice = JSON.parse(read("../src/dev/mice.generated.json"));
const map = read("../src/buttons/MouseMap.tsx");

test("every offered assignment has a unique name and is found again in its category", () => {
  for (const c of catalogue([{ key: "scroll_mode" }])) {
    const names = c.options.map((o) => o.label);
    assert.equal(new Set(names).size, names.length, c.id);
    for (const o of c.options) assert.equal(categoryOf(o.action), c.id, o.label);
  }
});

test("keys: no usage twice, F13 to F24 stay reserved, combinations read naturally", () => {
  const usages = Object.values(KEYS).map(([u]) => u);
  assert.equal(new Set(usages).size, usages.length);
  assert.ok(usages.every((u) => u < 0x68 || u > 0x73));
  assert.deepEqual([KEYS.KeyA[0], KEYS.Digit1[0], KEYS.Digit0[0], KEYS.F12[0], KEYS.Numpad1[0], KEYS.Numpad0[0]], [0x04, 0x1e, 0x27, 0x45, 0x59, 0x62]);
  assert.equal(keyText(MOD_CODES.ControlLeft | MOD_CODES.ShiftLeft, KEYS.KeyC[0]), "Ctrl + Shift + C");
  assert.ok(sameAction({ type: "key", mods: 1, usage: 4 }, { usage: 4, type: "key", mods: 1 }));
});

test("factory assignments of every model have a name", () => {
  for (const m of mice) for (const c of m.controls) assert.ok(actionText(c.factory), `${m.id} ${c.key}`);
});

test("controls are unique per model and plate", () => {
  for (const m of mice) {
    for (const panel of m.panels ? ["two", "six", "twelve"] : [null]) {
      const ids = m.controls.filter((c) => !c.panel || c.panel === panel).map((c) => c.id);
      assert.equal(new Set(ids).size, ids.length, `${m.id} ${panel}`);
    }
  }
});

test("the Naga Pro has its three plates and the drawing knows them", () => {
  const n = mice.find((m) => m.id === "razer-naga-pro");
  const count = (p) => n.controls.filter((c) => c.panel === p).length;
  assert.deepEqual([count("two"), count("six"), count("twelve")], [2, 6, 12]);
  for (const p of ['panel === "six"', 'panel === "two"', "grid.length === 12"]) assert.ok(map.includes(p), p);
});
