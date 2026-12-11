"""Shows captured feature-report traffic grouped under the UI action (marker) that caused it.

Usage: python tools/capture_view.py CAPTURE.jsonl MARKS.jsonl [--dev 5] [--since EPOCH] [--full]
"""
import json
import sys


def load(path):
    rows = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if line:
                try:
                    rows.append(json.loads(line))
                except json.JSONDecodeError:
                    pass
    return rows


def transfers(cap, dev):
    """Pair each SETUP with the next completion on the same device. Returns (t, setup, out_data, in_data)."""
    res, pending = [], None
    for r in cap:
        if r.get("dev") != dev:
            continue
        if r.get("stage") == "setup":
            pending = r
        elif r.get("stage") == "complete" and pending:
            res.append((pending["t"], pending["setup"], pending.get("data", ""), r.get("data", "")))
            pending = None
    return res


def describe(setup, out, inn):
    bm, req = int(setup[0:2], 16), int(setup[2:4], 16)
    wval = int(setup[6:8] + setup[4:6], 16)
    if bm == 0x21 and req == 0x09:
        return "SET", wval & 0xFF, out
    if bm == 0xA1 and req == 0x01:
        return "GET", wval & 0xFF, inn
    return f"bm{bm:02x}/r{req:02x}", wval, out or inn


def main():
    cap, marks = load(sys.argv[1]), load(sys.argv[2])
    dev = int(sys.argv[sys.argv.index("--dev") + 1]) if "--dev" in sys.argv else 5
    since = float(sys.argv[sys.argv.index("--since") + 1]) if "--since" in sys.argv else 0
    full = "--full" in sys.argv
    events = [(m["t"], "M", m) for m in marks if m["t"] >= since]
    events += [(t, "X", (s, o, i)) for t, s, o, i in transfers(cap, dev) if t >= since]
    events.sort(key=lambda e: e[0])
    for t, kind, e in events:
        if kind == "M":
            print(f"\n=== {t:.3f}  {e.get('op')}: {e.get('label', '')}")
        else:
            what, rid, data = describe(*e)
            d = data.rstrip("0") if not full else data
            if len(d) % 2:
                d += "0"
            print(f"  {t:.3f} {what} id{rid} len{len(data)//2:4}  {d[:16*2]} {d[16*2:200*2] if full else d[16*2:72*2]}")


if __name__ == "__main__":
    main()
