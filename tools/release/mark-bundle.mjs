// Marks a Tauri executable with the package type it is installed as, the way Tauri's bundler
// does when it builds an installer: the app reads it back (tauri::utils::platform::bundle_type)
// to know it was installed by an installer and may update itself. Peripheral Studio Setup
// installs the executable itself, so the mark is set here.
//
//   node tools/release/mark-bundle.mjs <exe> nsis
import { readFileSync, writeFileSync } from "node:fs";

const [exe, kind] = process.argv.slice(2);
const MARKS = { nsis: "NSS", msi: "MSI" };
if (!exe || !MARKS[kind]) {
  console.error("usage: mark-bundle.mjs <exe> nsis|msi");
  process.exit(2);
}
const prefix = Buffer.from("__TAURI_BUNDLE_TYPE_VAR_");
const want = Buffer.from(`__TAURI_BUNDLE_TYPE_VAR_${MARKS[kind]}`);
const buf = readFileSync(exe);
let at = buf.indexOf(prefix);
let n = 0;
while (at !== -1) {
  buf.write(MARKS[kind], at + prefix.length, "ascii");
  n++;
  at = buf.indexOf(prefix, at + prefix.length);
}
if (n !== 1) {
  console.error(`${exe}: expected one bundle-type mark, found ${n}`);
  process.exit(1);
}
writeFileSync(exe, buf);
if (!readFileSync(exe).includes(want)) process.exit(1);
console.log(`${exe}: marked as installed by ${kind}`);
