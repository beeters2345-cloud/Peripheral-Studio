"""Decodes Razer 90-byte feature reports from a capture, grouped by UI action marker.

Report layout (OpenRazer, razercommon.h):
  [0] status  [1] transaction id  [2..3] remaining packets  [4] protocol type
  [5] data size  [6] command class  [7] command id  [8..87] arguments  [88] crc (xor 2..87)  [89] reserved
Commands with bit 7 of the id set are reads (get). Repeated identical requests (Synapse polling) are
collapsed so that the writes an action causes stand out.

Usage: python tools/razer_decode.py CAPTURE.jsonl MARKS.jsonl [--dev 4] [--since EPOCH] [--reads] [--json OUT]
"""
import json
import sys

sys.path.insert(0, __file__.rsplit("\\", 1)[0])
from capture_view import load, transfers  # noqa: E402


def parse(hexdata):
    b = bytes.fromhex(hexdata)
    if len(b) < 90:
        return None
    size = b[5]
    crc = 0
    for x in b[2:88]:
        crc ^= x
    return {"tid": b[1], "proto": b[4], "size": size, "cls": b[6], "id": b[7], "args": b[8:8 + size],
            "crc_ok": crc == b[88], "status": b[0]}


def main():
    cap, marks = load(sys.argv[1]), load(sys.argv[2])
    dev = int(sys.argv[sys.argv.index("--dev") + 1]) if "--dev" in sys.argv else 4
    since = float(sys.argv[sys.argv.index("--since") + 1]) if "--since" in sys.argv else 0
    show_reads = "--reads" in sys.argv
    xs = [x for x in transfers(cap, dev) if x[0] >= since]
    ms = [m for m in marks if m["t"] >= since]
    timeline = sorted([(m["t"], "M", m) for m in ms] + [(x[0], "X", x) for x in xs], key=lambda e: e[0])
    out, cur = [], {"label": "(start)", "cmds": []}
    for t, kind, e in timeline:
        if kind == "M":
            out.append(cur)
            cur = {"label": e.get("label", ""), "t": t, "cmds": []}
            continue
        _, setup, o, i = e
        bm, req = int(setup[0:2], 16), int(setup[2:4], 16)
        if bm == 0x21 and req == 0x09:
            p = parse(o)
            if not p:
                continue
            is_read = bool(p["id"] & 0x80)
            if is_read and not show_reads:
                continue
            key = (p["cls"], p["id"], p["args"].hex())
            if any(c["key"] == key for c in cur["cmds"]):
                continue
            cur["cmds"].append({"key": key, "t": t, "cls": f"{p['cls']:#04x}", "id": f"{p['id']:#04x}",
                                "proto": f"{p['proto']:#04x}", "size": p["size"], "tid": f"{p['tid']:#04x}",
                                "args": p["args"].hex(" "), "crc_ok": p["crc_ok"]})
    out.append(cur)
    for a in out:
        if not a["cmds"]:
            continue
        print(f"\n=== {a['label']}")
        for c in a["cmds"]:
            print(f"   cls {c['cls']} id {c['id']} tid {c['tid']} size {c['size']:2} args {c['args']}{'' if c['crc_ok'] else '  (crc?)'}")
    if "--json" in sys.argv:
        for a in out:
            for c in a["cmds"]:
                c.pop("key", None)
        with open(sys.argv[sys.argv.index("--json") + 1], "w", encoding="utf-8") as f:
            json.dump(out, f, indent=1)


if __name__ == "__main__":
    main()
