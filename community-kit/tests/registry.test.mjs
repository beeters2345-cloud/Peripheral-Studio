import { test } from "node:test";
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, writeFileSync, readFileSync, rmSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { validatePackage } from "../tools/validate.mjs";
import { buildIndex, levelFor, cmpSemver } from "../tools/build-registry.mjs";

const examples = new URL("../examples/packages/", import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1");
const SHA = "a".repeat(40), SHA2 = "b".repeat(40);
const scratch = () => mkdtempSync(join(tmpdir(), "psreg-"));
const copyExamples = () => { const d = join(scratch(), "packages"); cpSync(examples, d, { recursive: true }); return d; };
const effectDir = (root) => join(root, "effects", "io.github.peripheral-studio.aurora-drift");
const edit = (file, f) => writeFileSync(file, f(readFileSync(file, "utf8")));

test("examples are valid and produce a complete index", () => {
  const idx = buildIndex({ packagesDir: examples, status: {}, repo: "o/r", commit: SHA, previous: null, now: "2026-12-19T00:00:00Z" });
  assert.equal(idx.packages.length, 6);
  const aur = idx.packages.find((p) => p.id.endsWith("aurora-drift"));
  assert.equal(aur.verification, "official");
  assert.equal(aur.versions[0].effects[0].name, "Aurora Drift");
  for (const f of aur.versions[0].files) {
    assert.match(f.url, new RegExp(`^https://raw.githubusercontent.com/o/r/${SHA}/packages/effects/`));
    assert.match(f.sha256, /^[0-9a-f]{64}$/);
  }
});

test("history is kept, unchanged versions keep their commit, republishing changed files is refused", () => {
  const dir = copyExamples();
  const first = buildIndex({ packagesDir: dir, status: {}, repo: "o/r", commit: SHA, previous: null });
  // Unchanged: same entry, still pinned to the first commit.
  const same = buildIndex({ packagesDir: dir, status: {}, repo: "o/r", commit: SHA2, previous: first });
  assert.equal(same.packages.find((p) => p.id.endsWith("aurora-drift")).versions[0].commit, SHA);
  // Changed file, same version: refused.
  edit(join(effectDir(dir), "README.md"), (s) => s + "\nmore\n");
  assert.throws(() => buildIndex({ packagesDir: dir, status: {}, repo: "o/r", commit: SHA2, previous: first }), /already published with different files/);
  // New version: both kept, newest is latest.
  edit(join(effectDir(dir), "extension.json"), (s) => s.replace('"version": "1.0.0"', '"version": "1.1.0"'));
  const next = buildIndex({ packagesDir: dir, status: {}, repo: "o/r", commit: SHA2, previous: first });
  const aur = next.packages.find((p) => p.id.endsWith("aurora-drift"));
  assert.deepEqual(aur.versions.map((v) => v.version), ["1.0.0", "1.1.0"]);
  assert.equal(aur.latest, "1.1.0");
  // A removed folder stays listed (for installed copies) but marked.
  rmSync(effectDir(dir), { recursive: true });
  const gone = buildIndex({ packagesDir: dir, status: {}, repo: "o/r", commit: SHA2, previous: next });
  assert.equal(gone.packages.find((p) => p.id.endsWith("aurora-drift")).listed, false);
});

test("verification comes from the registry status, never the package", () => {
  assert.equal(levelFor("io.github.someone.x", {}), "experimental");
  assert.equal(levelFor("io.github.someone.x", { packages: { "io.github.someone.x": { verification: "community-verified" } } }), "community-verified");
  assert.equal(levelFor("io.github.peripheral-studio.x", { revoked: { "io.github.peripheral-studio.x": "unsafe" } }), "revoked");
  assert.equal(levelFor("io.github.someone.x", { packages: { "io.github.someone.x": { verification: "super-official" } } }), "experimental");
  assert.ok(cmpSemver("1.0.0-alpha.2", "1.0.0") < 0 && cmpSemver("1.10.0", "1.9.0") > 0);
});

test("the validator refuses unsafe or broken packages", () => {
  const dir = copyExamples();
  const e = effectDir(dir);
  const check = () => validatePackage(e, { category: "effects" });
  assert.ok(check().ok);

  writeFileSync(join(e, "run.exe"), Buffer.from("MZ\x90\x00"));
  assert.ok(check().problems.some((p) => /\.exe files are not allowed/.test(p)));
  assert.ok(check().problems.some((p) => /looks like a program/.test(p)));
  rmSync(join(e, "run.exe"));

  writeFileSync(join(e, "notes.txt"), Buffer.from("PK\x03\x04zip"));
  assert.ok(check().problems.some((p) => /looks like a program or an archive/.test(p)));
  rmSync(join(e, "notes.txt"));

  writeFileSync(join(e, "big.txt"), "x".repeat(600 * 1024));
  assert.ok(check().problems.some((p) => /files may be at most/.test(p)));
  rmSync(join(e, "big.txt"));

  edit(join(e, "effect.psfx"), (s) => s.replace("color = c * glow * brightness;", "color = c * glow * brightness * (1 + level);"));
  assert.ok(check().problems.some((p) => /reads audio-capture but the manifest does not declare it/.test(p)));
  edit(join(e, "effect.psfx"), (s) => s.replace(" * (1 + level)", ""));

  edit(join(e, "effect.psfx"), (s) => s + "\nlet broken = ;\n");
  assert.ok(!check().ok);
  edit(join(e, "effect.psfx"), (s) => s.replace("\nlet broken = ;\n", ""));

  edit(join(e, "extension.json"), (s) => s.replace('"contents": [', '"permissions": ["network"],\n  "contents": ['));
  assert.ok(check().problems.some((p) => /network is reserved/.test(p)));
  edit(join(e, "extension.json"), (s) => s.replace('"permissions": ["network"],\n  ', ""));

  edit(join(e, "extension.json"), (s) => s.replace('"kind": "lighting-effect"', '"kind": "device-driver"'));
  assert.ok(check().problems.some((p) => /device-driver content cannot be installed/.test(p)));
  edit(join(e, "extension.json"), (s) => s.replace('"kind": "device-driver"', '"kind": "lighting-effect"'));

  assert.ok(validatePackage(e, { category: "devices" }).problems.some((p) => /belongs in another folder/.test(p)));
  assert.ok(check().ok, "restored");

  // A device definition cannot claim verification.
  const d = join(dir, "devices", "io.github.peripheral-studio.wooting-60he");
  edit(join(d, "device.json"), (s) => s.replace('"status": "detection_only"', '"status": "verified"'));
  assert.ok(validatePackage(d, { category: "devices" }).problems.some((p) => /cannot claim verified/.test(p)));
  // Folder name must equal the id.
  const wrong = join(scratch(), "wrong-name");
  mkdirSync(wrong); cpSync(e, wrong, { recursive: true });
  assert.ok(validatePackage(wrong).problems.some((p) => /folder must be named after the id/.test(p)));
});
