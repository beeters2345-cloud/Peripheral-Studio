"""Privacy filter for USBPcap: keeps only USB control transfers of the chosen devices.

Reads a classic pcap stream from stdin (USBPcapCMD -o -), writes one JSON line per control transfer
to the output file, and drops everything else in memory. Interrupt transfers (keystrokes, mouse
movement) and audio are never written to disk.

Run elevated together with USBPcapCMD (see tools/capture_start.ps1):
  USBPcapCMD.exe -d \\\\.\\USBPcap3 --devices 4,5 -o - | python usb_control_filter.py OUT.jsonl STOPFILE 4 5
Stops when STOPFILE exists.

Each line: {"t": epoch, "dev": addr, "dir": "out"|"in", "stage": "setup"|"data"|"status"|"complete",
            "func": urb_function, "setup": hex8 (setup stage only), "data": hex}
"""
import json
import os
import struct
import sys

STAGES = {0: "setup", 1: "data", 2: "status", 3: "complete"}


def main():
    out_path, stop_path = sys.argv[1], sys.argv[2]
    keep = {int(a) for a in sys.argv[3:]}
    src = sys.stdin.buffer
    gh = src.read(24)
    if len(gh) < 24:
        return
    endian = "<" if gh[:4] == b"\xd4\xc3\xb2\xa1" else ">"
    with open(out_path, "a", encoding="utf-8") as out:
        out.write(json.dumps({"event": "capture_started", "pid": os.getpid()}) + "\n")
        out.flush()
        while not os.path.exists(stop_path):
            rh = src.read(16)
            if len(rh) < 16:
                break
            ts_s, ts_us, incl, _orig = struct.unpack(endian + "IIII", rh)
            pkt = src.read(incl)
            if len(pkt) < 27:
                continue
            hlen, _irp, _status, func, info, _bus, dev, ep, ttype, dlen = struct.unpack("<HQIHBHHBBI", pkt[:27])
            if ttype != 2 or dev not in keep:  # 2 = control transfer
                continue
            stage = pkt[27] if hlen >= 28 else None
            payload = pkt[hlen:hlen + dlen]
            rec = {"t": ts_s + ts_us / 1e6, "dev": dev, "dir": "in" if info & 1 else "out",
                   "stage": STAGES.get(stage, stage), "func": func, "ep": ep}
            if stage == 0 and len(payload) >= 8:
                rec["setup"], payload = payload[:8].hex(), payload[8:]
            rec["data"] = payload.hex()
            out.write(json.dumps(rec) + "\n")
            out.flush()
        out.write(json.dumps({"event": "capture_stopped"}) + "\n")


if __name__ == "__main__":
    main()
