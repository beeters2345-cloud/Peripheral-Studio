import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { outcome, problems, summarise } from "../tools/check-report.mjs";

const good = () => {
  const device = { name: "Logitech G815", definition: "logitech-g815", driver: "logitech-g815", usb: "046D:C33F", connection: "wired", interfaces: ["if1 FF43:0602"], arrangement: "ISO", lights: 2 };
  const answers = [{ step: "dark", ok: true }, { step: "light", led: 1, key: "Esc", seen: "this" }, ...["red", "green", "blue", "white"].map((c) => ({ step: "colour", sent: c, seen: c })), { step: "returned", seen: "yes" }];
  return { format: "peripheral-studio-compat/1", appVersion: "0.5.0", platform: "windows", date: "2026-12-24", device, answers, outcome: "first_light" };
};
const check = (r) => problems(JSON.stringify(r));

test("a report the app writes passes", () => assert.deepEqual(check(good()), []));

test("anything that identifies the sender is refused", () => {
  for (const notes of ["see C:\\Users\\someone\\log.txt", "/home/someone", "a@b.example", "USB\\VID_046D&PID_C33F\\123"]) assert.ok(check({ ...good(), notes }).length, notes);
  assert.ok(check({ ...good(), serial: "A1" }).length);
  const r = good(); r.device.serial = "A1";
  assert.ok(check(r).length);
});

test("the outcome is worked out again, not believed", () => {
  assert.ok(check({ ...good(), outcome: "full_map" }).length);
  const r = good();
  r.answers.push({ step: "light", led: 2, key: "F1", seen: "this" });
  assert.equal(outcome(r.device, r.answers), "full_map");
  r.answers.push({ step: "light", led: 3, key: "F2", seen: "another" });
  assert.equal(outcome(r.device, r.answers), "problem");
});

test("damaged and odd files are errors, not crashes", () => {
  for (const t of ["", "[]", "null", "{}", '{"device":{},"answers":[null]}', '{"device":{},"answers":[{"step":"constructor"}]}']) assert.ok(problems(t).length, t);
});

test("a summary never calls a model ready on one report or with a problem", () => {
  const full = { ...good(), outcome: "full_map" };
  assert.equal(summarise([full])[0].readyForReview, false);
  assert.equal(summarise([full, good()])[0].readyForReview, true);
  assert.equal(summarise([full, good(), { ...good(), outcome: "problem" }])[0].readyForReview, false);
});

test("the checker knows every field of the published schema", () => {
  const schema = JSON.parse(readFileSync(new URL("../schemas/compatibility-report.schema.json", import.meta.url), "utf8"));
  const r = { ...good(), notes: "x" }; r.device.firmware = "1";
  assert.deepEqual(Object.keys(r).sort(), Object.keys(schema.properties).sort());
  assert.deepEqual(Object.keys(r.device).sort(), Object.keys(schema.properties.device.properties).sort());
  assert.deepEqual(check(r), []);
});
