#!/bin/sh
# Builds PeripheralStudio.run: run-header.sh followed by a tar.gz holding the installer AppImage
# and payload.bin (the app's AppImage, DEB, RPM, device-access rule and icon).
#   tools/installer/makerun.sh <installer.AppImage> <payload.bin> <out.run>
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "$1" "$work/PeripheralStudioSetup.AppImage"
chmod 0755 "$work/PeripheralStudioSetup.AppImage"
cp "$2" "$work/payload.bin"
lines=$(wc -l < "$here/run-header.sh")
skip=$((lines + 1))
sed "s/__SKIP__/$skip/" "$here/run-header.sh" > "$3"
tar -C "$work" -czf - PeripheralStudioSetup.AppImage payload.bin >> "$3"
chmod 0755 "$3"
# The header must end exactly where the archive starts.
[ "$(head -n "$lines" "$3" | tail -n 1)" = "exit \$code" ] || { echo "header length mismatch" >&2; exit 1; }
echo "$3: $(wc -c < "$3") bytes"
