// The version lives in one place: [workspace.package] version in Cargo.toml.
// This copies it to app/package.json, and with --check fails when they differ or when the
// given tag (e.g. v1.2.0) does not match. Used by the release workflow.
//   node tools/release/sync-version.mjs            # write
//   node tools/release/sync-version.mjs --check v1.2.0
import { readFileSync, writeFileSync } from "node:fs";

const cargo = readFileSync("Cargo.toml", "utf8");
const m = /\[workspace\.package\][^\[]*?\nversion\s*=\s*"([^"]+)"/s.exec(cargo);
if (!m) throw new Error("no [workspace.package] version in Cargo.toml");
const version = m[1];
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) throw new Error(`not semver: ${version}`);

const pkgPath = "app/package.json";
const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
const check = process.argv.includes("--check");
const tag = check ? process.argv[process.argv.indexOf("--check") + 1] : undefined;

if (check) {
  const problems = [];
  if (pkg.version !== version) problems.push(`app/package.json has ${pkg.version}, Cargo.toml has ${version}`);
  if (tag && tag.replace(/^v/, "") !== version) problems.push(`tag ${tag} does not match version ${version}`);
  const log = readFileSync("CHANGELOG.md", "utf8");
  if (!new RegExp(`^## \\[${version.replace(/\./g, "\\.")}\\]`, "m").test(log)) problems.push(`CHANGELOG.md has no "## [${version}]" section`);
  if (problems.length) { console.error(problems.join("\n")); process.exit(1); }
  console.log(`version ${version} ok${tag ? ` (tag ${tag})` : ""}`);
} else {
  pkg.version = version;
  writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n");
  console.log(`app/package.json → ${version}`);
}
