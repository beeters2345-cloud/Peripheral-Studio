// The JavaScript PSFX must agree with the Rust engine on every shared case.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { compile, PsfxError } from "../psfx.mjs";

const doc = JSON.parse(readFileSync(new URL("../psfx-conformance.json", import.meta.url), "utf8"));

test("conformance cases match the Rust engine", () => {
  const failures = [];
  for (const c of doc.cases) {
    let prog;
    try {
      prog = compile(c.src, doc.params);
    } catch (e) {
      if (!(e instanceof PsfxError)) throw e;
      if (!c.error) failures.push(`${JSON.stringify(c.src)}: ${e.message}`);
      else if (!e.detail.includes(c.error)) failures.push(`${JSON.stringify(c.src)}: ${e.detail} lacks ${c.error}`);
      continue;
    }
    if (c.error) { failures.push(`${JSON.stringify(c.src)}: compiled, expected ${c.error}`); continue; }
    const got = prog.run(doc.inputs);
    if (got.some((g, k) => Math.abs(g - c.expect[k]) > 2e-3)) failures.push(`${JSON.stringify(c.src)}: got ${got}, want ${c.expect}`);
  }
  assert.deepEqual(failures, []);
});

test("input use is reported like the engine", () => {
  const p = compile("color = gray(level + press);");
  assert.ok(p.usesAudio && p.usesKeys && !p.usesTime);
});
