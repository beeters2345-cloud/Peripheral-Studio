"""Read-only backup of an AULA F75's persistent settings over the USB cable.

Only read commands that other projects have verified on wired 258A:010C hardware are allowed.
Each read is a SET_FEATURE carrying the read request (command | 0x80) followed by a GET_FEATURE,
exactly as the official app does for 0x82. No write command can be sent: `request()` rejects
anything outside READ_ALLOW.

Usage: .venv\\Scripts\\python -I tools\\f75_backup.py [--out DIR]
Default output: %APPDATA%\\PeripheralStudio\\backups\\f75-<timestamp>\\
"""
import datetime
import hashlib
import json
import os
import sys
import time

import hid
import psutil

VID, PID = 0x258A, 0x010C
REPORT_ID, REPORT_LEN, HEADER = 0x06, 520, 8
EXPECTED_ID = bytes([0x03, 0x00, 0x00, 0x00, 0x00, 0xCD])  # KB.ini Psd for the tri-mode F75 ("Dev\kb\1")

# cmd -> (name, payload length requested). All are read commands (bit 7 set).
READ_ALLOW = {
    0x82: ("device_id", 0x0006),   # official app, verified here
    0x84: ("led_block", 0x0080),   # Lumen75, Keylux (hardware)
    0x83: ("keymap", 0x0200),      # Lumen75; layer index = sub (official app writes sub 0..3)
    0x8A: ("palette", 0x0200),     # Lumen75 (hardware)
    0x86: ("perkey_colors", 0x017A),  # Keylux (hardware)
}
FIRMWARE_REGION_CMDS = {0x88, 0x8B, 0x8E, 0x91}  # return firmware code: never sent
LAYERS = (0, 1, 2, 3)  # the official app writes all four with 0x03 sub 0..3 (captured 2026-12-11)


def request(dev, cmd, sub=0):
    if cmd not in READ_ALLOW or cmd in FIRMWARE_REGION_CMDS or not cmd & 0x80:
        raise PermissionError(f"command 0x{cmd:02X} is not on the read allow-list")
    length = READ_ALLOW[cmd][1]
    pkt = bytearray(REPORT_LEN)
    pkt[0:8] = bytes([REPORT_ID, cmd, sub, 0x00, 0x01, 0x00, length & 0xFF, length >> 8])
    dev.send_feature_report(bytes(pkt))
    time.sleep(0.03)
    reply = bytes(dev.get_feature_report(REPORT_ID, REPORT_LEN))
    if len(reply) < HEADER or reply[0] != REPORT_ID or reply[1] != cmd or reply[2] != sub:
        raise IOError(f"0x{cmd:02X}/{sub}: reply does not echo the request ({reply[:8].hex(' ')}, {len(reply)} bytes)")
    return reply[HEADER:HEADER + length], reply


def find_config_collection():
    """The config collection is the vendor (0xFF00) collection whose descriptor has a 519-byte Feature report id 6."""
    candidates = []
    for d in hid.enumerate(VID, PID):
        if d["usage_page"] != 0xFF00:
            continue
        dev = hid.device()
        try:
            dev.open_path(d["path"])
            desc = bytes(dev.get_report_descriptor())
        finally:
            dev.close()
        # 85 06 (report id 6) ... 96 07 02 (report count 519) ... b1 (Feature)
        if b"\x85\x06" in desc and b"\x96\x07\x02" in desc:
            candidates.append(d["path"])
    if len(candidates) != 1:
        raise SystemExit(f"expected exactly one config collection, found {len(candidates)}")
    return candidates[0]


def main():
    if any((p.info["name"] or "").lower() == "oemdrv.exe" for p in psutil.process_iter(["name"])):
        raise SystemExit("The official AULA app (OemDrv.exe) is running and shares this channel. Quit it first.")

    out = None
    if "--out" in sys.argv:
        out = sys.argv[sys.argv.index("--out") + 1]
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    out = out or os.path.join(os.environ["APPDATA"], "PeripheralStudio", "backups", f"f75-{stamp}")

    path = find_config_collection()
    dev = hid.device()
    dev.open_path(path)
    try:
        ident, _ = request(dev, 0x82, sub=1)  # same request bytes the official app sends
        print("device id:", ident.hex(" "))
        if ident != EXPECTED_ID:
            raise SystemExit("Device id does not match the tri-mode F75. Stopping before any further reads.")

        blocks = {}
        led, _ = request(dev, 0x84)
        if led[-2:] != b"\x5A\xA5":
            raise SystemExit(f"LED block lacks the 5A A5 signature ({led[-2:].hex()}). Stopping.")
        blocks["led_block"] = led
        for layer in LAYERS:
            blocks[f"keymap_layer{layer}"], _ = request(dev, 0x83, sub=layer)
        blocks["palette"], _ = request(dev, 0x8A)
        try:
            blocks["perkey_colors"], _ = request(dev, 0x86)
        except IOError as e:  # FaizAsta treats a failed read as "not available over the cable"
            print("per-key colours not readable:", e)

        # Read everything a second time and compare, so a backup is only kept if it is stable.
        second = {"led_block": request(dev, 0x84)[0], "palette": request(dev, 0x8A)[0]}
        for layer in LAYERS:
            second[f"keymap_layer{layer}"] = request(dev, 0x83, sub=layer)[0]
        if "perkey_colors" in blocks:
            second["perkey_colors"] = request(dev, 0x86)[0]
        unstable = [k for k, v in second.items() if v != blocks[k]]
        if unstable:
            raise SystemExit(f"Reads were not stable for {unstable}. No backup written.")
    finally:
        dev.close()

    os.makedirs(out, exist_ok=True)
    manifest = {"device": f"{VID:04X}:{PID:04X}", "device_id": ident.hex(), "created": stamp,
                "tool": "tools/f75_backup.py", "files": {}}
    for name, data in blocks.items():
        fn = os.path.join(out, f"{name}.bin")
        with open(fn, "wb") as f:
            f.write(data)
        manifest["files"][f"{name}.bin"] = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
        print(f"{name:16} {len(data):4} bytes  sha256 {manifest['files'][name + '.bin']['sha256'][:16]}â€¦")
    with open(os.path.join(out, "manifest.json"), "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)
    print("backup written to", out)


if __name__ == "__main__":
    main()
