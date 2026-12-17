#!/bin/sh
# Peripheral Studio Setup for Linux (beta).
#
# Start it by double-clicking it (if your file manager asks, choose "Run"), or from a terminal:
#     sh PeripheralStudio.run
# A downloaded file is not executable until you allow it: right-click › Properties › Permissions ›
# "Allow executing file as program", or `chmod +x PeripheralStudio.run`.
#
# It unpacks itself into a temporary folder, opens the installer window (no terminal needed), and
# removes the temporary folder when the installer closes. Nothing is installed until you choose.
# Options for scripts and administrators: sh PeripheralStudio.run --silent --help
set -eu
SKIP=__SKIP__
tmp=$(mktemp -d "${TMPDIR:-/tmp}/peripheral-studio-setup.XXXXXX")
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT HUP INT TERM
if [ "${1:-}" = "--help" ]; then
  echo "sh PeripheralStudio.run [--silent [--method appimage|deb|rpm] [--dir <folder>] [--no-menu-shortcut] [--no-startup] [--no-auto-update] [--no-udev] [--uninstall [--remove-data]] [--log <file>]]"
  exit 0
fi
tail -n +"$SKIP" "$0" | tar -xzf - -C "$tmp"
set +e
"$tmp/PeripheralStudioSetup.AppImage" --appimage-extract-and-run --payload "$tmp/payload.bin" "$@"
code=$?
exit $code
