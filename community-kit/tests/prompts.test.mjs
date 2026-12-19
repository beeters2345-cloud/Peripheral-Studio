import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { fieldsOf, generatePrompt, deviceValues, scrub, UNKNOWN } from "../prompt-generator.mjs";

const dir = new URL("../prompts/", import.meta.url);
const read = (f) => readFileSync(new URL(f, dir), "utf8");
const includes = Object.fromEntries(readdirSync(dir).filter((f) => f.startsWith("_")).map((f) => [f, read(f)]));
const templates = readdirSync(dir).filter((f) => f.endsWith(".md") && !f.startsWith("_"));

test("every template declares fields and fills completely", () => {
  assert.equal(templates.length, 7);
  for (const t of templates) {
    const text = read(t);
    const fields = fieldsOf(text);
    assert.ok(fields.length >= 4, `${t} has fields`);
    const out = generatePrompt(text, {}, includes);
    assert.ok(!/\{\{/.test(out), `${t} leaves no placeholders`);
    assert.ok(out.includes(UNKNOWN), `${t} marks blanks as unknown`);
    assert.ok(out.includes("Ground rules"), `${t} includes the rules`);
  }
});

test("device values fill the device prompt and never carry personal data", () => {
  const d = { name: "AULA F75", vendor: "AULA", kind: "keyboard", connection: "wired", vid: 0x258a, pid: 0x010c, lighting: { kind: "per_key_rgb" }, definition: "aula-f75", adapter: "aula-f75" };
  const out = generatePrompt(read("device-compatibility.md"), { ...deviceValues(d, "Windows 11"), KNOWN_PROBLEMS: "see C:\\Users\\someone\\log.txt, mail me at a.b@example.com, USB\\VID_258A&PID_010C\\7&E3&0&4" }, includes);
  assert.ok(out.includes("258A:010C") && out.includes("AULA F75"));
  assert.ok(!out.includes("someone") && !out.includes("a.b@example.com") && !out.includes("7&E3&0&4"), "scrubbed");
  assert.equal(scrub("serial: ABC123"), "serial: <removed>");
});
