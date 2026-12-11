"""Restores an AULA F75 (wired) from a backup made by tools/f75_backup.py.

Every write uses the exact frame the official AULA app sends for that block, as captured with
USBPcap on 2026-12-11 (research/aula-f75.md, "Official app capture"). Each block is read back
afterwards and must match the backup byte for byte.

  keymap layer L : 06 03 LL 00 01 00 00 02 + 512 bytes      read back 0x83 sub L
  LED block      : 06 04 00 00 01 00 80 00 + 128 bytes      read back 0x84
  palette        : 06 0A 00 00 01 00 00 02 + 512 bytes      read back 0x8A
  per-key colour : 06 06 00 00 01 00 80 01 + 378 bytes + 6 zero bytes (the app sends 384)
                                                            read back 0x86 (378 bytes)

Usage: .venv\\Scripts\\python -I tools\\f75_restore.py [BACKUP_DIR]   (default: oldest backup)
"""
import glob
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import f75_backup as fb  # noqa: E402
import hid  # noqa: E402
import psutil  # noqa: E402

# block file -> (write cmd, sub, length field, padded payload size, read cmd)
PLAN = [
    ("keymap_layer0.bin", 0x03, 0, 0x0200, 512, 0x83),
    ("keymap_layer1.bin", 0x03, 1, 0x0200, 512, 0x83),
    ("keymap_layer2.bin", 0x03, 2, 0x0200, 512, 0x83),
    ("keymap_layer3.bin", 0x03, 3, 0x0200, 512, 0x83),
    ("led_block.bin", 0x04, 0, 0x0080, 128, 0x84),
    ("palette.bin", 0x0A, 0, 0x0200, 512, 0x8A),
    ("perkey_colors.bin", 0x06, 0, 0x0180, 384, 0x86),
]
WRITE_ALLOW = {0x03, 0x04, 0x06, 0x0A}


def write_block(dev, cmd, sub, length, payload):
    if cmd not in WRITE_ALLOW:
        raise PermissionError(f"write 0x{cmd:02X} is not allowed")
    pkt = bytearray(fb.REPORT_LEN)
    pkt[0:8] = bytes([fb.REPORT_ID, cmd, sub, 0x00, 0x01, 0x00, length & 0xFF, length >> 8])
    pkt[8:8 + len(payload)] = payload
    dev.send_feature_report(bytes(pkt))
    time.sleep(0.1)


def main():
    if any((p.info["name"] or "").lower() == "oemdrv.exe" for p in psutil.process_iter(["name"])):
        raise SystemExit("Quit the official AULA app (OemDrv.exe) first.")
    dirs = sorted(glob.glob(os.path.join(os.environ["APPDATA"], "PeripheralStudio", "backups", "f75-*")))
    bdir = sys.argv[1] if len(sys.argv) > 1 else dirs[0]
    blocks = {}
    plan = [p for p in PLAN if os.path.exists(os.path.join(bdir, p[0]))]  # old backups lack layers 2/3
    for fn, *_ in plan:
        with open(os.path.join(bdir, fn), "rb") as f:
            blocks[fn] = f.read()
    if blocks["led_block.bin"][-2:] != b"\x5A\xA5" or blocks["keymap_layer0.bin"][-2:] != b"\x5A\xA5":
        raise SystemExit("backup blocks lack the 5A A5 signature")

    dev = hid.device()
    dev.open_path(fb.find_config_collection())
    ok_all = True
    try:
        ident, _ = fb.request(dev, 0x82, sub=1)
        if ident != fb.EXPECTED_ID:
            raise SystemExit("Not the tri-mode F75. Nothing written.")
        for fn, cmd, sub, length, padded, rcmd in plan:
            data = blocks[fn]
            write_block(dev, cmd, sub, length, data + bytes(padded - len(data)))
            back = None
            for _ in range(3):
                back, _ = fb.request(dev, rcmd, sub=sub)
                if back == data:
                    break
                time.sleep(0.15)
            ok = back == data
            ok_all &= ok
            print(f"{fn:20} write 0x{cmd:02X} sub{sub}: {'read-back matches backup' if ok else 'MISMATCH'}")
    finally:
        dev.close()
    print("RESTORE OK" if ok_all else "RESTORE INCOMPLETE")
    sys.exit(0 if ok_all else 1)


if __name__ == "__main__":
    main()
