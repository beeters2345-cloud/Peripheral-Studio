#!/usr/bin/env bash
# Builds PeripheralStudio-Setup.exe around the app already built in target/release:
#   1. the app, marked as installed by an installer (so it updates itself);
#   2. uninstall.exe: the installer without files inside, copied into every installation;
#   3. the payload (every file checksummed), embedded into the final installer.
# The result is also the update package installed copies download.
#
#   tools/release/windows-setup.sh <version> <out.exe>
# Optional: PFX and PFX_PASSWORD to Authenticode-sign the executables; TAURI_CLI.
set -euo pipefail
v="$1"
out="$2"
cli="${TAURI_CLI:-@tauri-apps/cli@2.13.0}"
root="$(pwd)"
stage="$root/stage/windows"
rm -rf "$stage"
mkdir -p "$stage/app" "$(dirname "$out")"

sign() {
  if [ -n "${PFX:-}" ]; then
    signtool=$(ls "/c/Program Files (x86)/Windows Kits/10/bin/"*/x64/signtool.exe | sort -V | tail -1)
    "$signtool" sign /fd sha256 /tr http://timestamp.digicert.com /td sha256 /f "$PFX" /p "$PFX_PASSWORD" "$1"
  fi
}

cp target/release/peripheral-studio.exe "$stage/app/peripheral-studio.exe"
node tools/release/mark-bundle.mjs "$stage/app/peripheral-studio.exe" nsis
sign "$stage/app/peripheral-studio.exe"
cp LICENSE NOTICE THIRD_PARTY_NOTICES.md "$stage/app/"
if [ -f app/src-tauri/licenses/THIRD_PARTY_LICENSES.html ]; then cp app/src-tauri/licenses/THIRD_PARTY_LICENSES.html "$stage/app/"; fi

(cd app/installer && PS_INSTALLER_PAYLOAD="" npx --yes "$cli" build --no-bundle --ci)
cp target/release/peripheral-studio-installer.exe "$stage/app/uninstall.exe"
sign "$stage/app/uninstall.exe"

cargo run --release --locked -p ps-payload --bin ps-pack -- "$stage/payload.bin" --version "$v" --platform windows --arch x86_64 --dir "app/=$stage/app"

(cd app/installer && PS_INSTALLER_PAYLOAD="$stage/payload.bin" npx --yes "$cli" build --no-bundle --ci)
cp target/release/peripheral-studio-installer.exe "$out"
sign "$out"
ls -la "$stage/app" "$out"
