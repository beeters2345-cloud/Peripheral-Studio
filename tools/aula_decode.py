"""Decodes an AULA F75 capture session: for every UI action, which blocks the official app wrote and
which bytes changed compared with the block's previous state.

Usage: python tools/aula_decode.py CAPTURE.jsonl MARKS.jsonl [--since EPOCH] [--json OUT]
"""
import json
import sys

sys.path.insert(0, __file__.rsplit("\\", 1)[0])
from capture_view import load, transfers  # noqa: E402

NAMES = {0x02: "id", 0x03: "keymap", 0x04: "led", 0x05: "macro", 0x06: "perkey", 0x07: "cmd07", 0x08: "live",
         0x09: "cmd09", 0x0A: "palette", 0x0B: "cmd0B", 0x0C: "cmd0C", 0x0D: "cmd0D", 0x11: "reset"}


def frame(hexdata):
    b = bytes.fromhex(hexdata)
    if len(b) < 8 or b[0] != 6:
        return None
    length = b[6] | b[7] << 8
    return {"cmd": b[1], "sub": b[2], "b3": b[3], "total": b[4], "index": b[5], "len": length,
            "data": b[8:8 + length], "raw": b}


def diff(old, new):
    if old is None:
        return "first sight"
    ch = [(i, old[i] if i < len(old) else None, new[i]) for i in range(len(new)) if i >= len(old) or old[i] != new[i]]
    if not ch:
        return "no change"
    return " ".join(f"[{i}]{o:02x}>{n:02x}" if o is not None else f"[{i}]>{n:02x}" for i, o, n in ch[:40]) + \
        (f" ... (+{len(ch) - 40})" if len(ch) > 40 else "")


def key_names(path=r"C:\Program Files (x86)\AULA\F75\Dev\kb\1\KB.ini"):
    """Matrix index -> key name, from the official app's layout file (read only)."""
    import re
    names, last, in_key = {}, None, False
    try:
        lines = open(path, encoding="latin-1").read().splitlines()
    except OSError:
        return names
    for line in lines:
        if line.strip() == "[KEY]":
            in_key = True
            continue
        if in_key and line.startswith("["):
            break
        if in_key:
            if line.startswith(";"):
                last = line[1:].strip()
            m = re.match(r"K\d+=.*,\s*(\d+)\s*$", line)
            if m and last:
                names[int(m.group(1))] = last
    return names


NAMES_KEY = key_names()


def keymap_diff(old, new):
    if old is None:
        return "first sight"
    ch = [f"{NAMES_KEY.get(i // 4, '#' + str(i // 4))}: {old[i:i+4].hex(' ')} > {new[i:i+4].hex(' ')}"
          for i in range(0, min(len(old), len(new)), 4) if old[i:i+4] != new[i:i+4]]
    return ("\n        " + "\n        ".join(ch)) if ch else "no change"


def main():
    cap, marks = load(sys.argv[1]), load(sys.argv[2])
    since = float(sys.argv[sys.argv.index("--since") + 1]) if "--since" in sys.argv else 0
    xs = transfers(cap, 5)
    state = {}
    out = []
    timeline = sorted([(m["t"], "M", m) for m in marks] + [(x[0], "X", x) for x in xs], key=lambda e: e[0])
    cur = {"label": "(before first action)", "writes": [], "reads": []}
    for t, kind, e in timeline:
        if kind == "M":
            out.append(cur)
            cur = {"label": e.get("label", e.get("op")), "t": t, "writes": [], "reads": []}
            continue
        _, setup, o, i = e
        bm = int(setup[0:2], 16)
        if bm == 0x21:
            f = frame(o)
            if not f:
                continue
            key = (f["cmd"], f["sub"])
            if f["cmd"] & 0x80:
                cur["reads"].append(f"{NAMES.get(f['cmd'] & 0x7F, hex(f['cmd']))}-read sub{f['sub']} len{f['len']:#x}")
                continue
            d = (keymap_diff if f["cmd"] == 0x03 else diff)(state.get(key), f["data"])
            cur["writes"].append({"cmd": f"{f['cmd']:#04x}", "name": NAMES.get(f["cmd"], "?"), "sub": f["sub"],
                                  "hdr": f["raw"][:8].hex(" "), "len": f["len"], "diff": d,
                                  "data": f["data"].hex()})
            state[key] = f["data"]
        elif bm == 0xA1:
            f = frame(i)
            if f and f["cmd"] & 0x80:
                state.setdefault((f["cmd"] & 0x7F, f["sub"]), f["data"])
    out.append(cur)
    for a in out:
        if (not a["writes"] and not a["reads"]) or a.get("t", 0) < since:
            continue
        print(f"\n=== {a['label']}")
        if a["reads"]:
            print("   reads:", ", ".join(a["reads"]))
        for w in a["writes"]:
            print(f"   WRITE {w['name']}({w['cmd']}) sub{w['sub']} len{w['len']:#x} hdr[{w['hdr']}]: {w['diff']}")
    if "--json" in sys.argv:
        with open(sys.argv[sys.argv.index("--json") + 1], "w", encoding="utf-8") as f:
            json.dump(out, f, indent=1)


if __name__ == "__main__":
    main()
