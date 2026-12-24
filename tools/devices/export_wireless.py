"""Writes crates/ps-devices/wireless.tsv: what the ids a Logitech receiver reports stand for.

    python tools/devices/export_wireless.py <research folder>

A Logitech receiver names a paired device by a wireless id, which is not its USB id. Source:
libratbag's device files (MIT). A device that is not listed is shown under the name it gave the
receiver itself. ASUS receivers report ids that are also USB ids, so they need no table.
Columns: vendor id, wireless id, vendor, model, kind, definition (empty without one).
"""
import json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / "crates/ps-devices"
by_usb = {}
for p in (ROOT / "devices").glob("*.json"):
    d = json.loads(p.read_text(encoding="utf-8"))
    for u in d["usb"]:
        by_usb.setdefault(f"{u['vid']}:{u['pid']}", set()).add(d["id"])
rows = {}
for f in sorted((Path(sys.argv[1]) / "external/phase1/libratbag/data/devices").glob("*.device")):
    t = f.read_text(encoding="utf-8")
    name, match = re.search(r"^Name=(.*)", t, re.M)[1], re.search(r"^DeviceMatch=(.*)", t, re.M)[1]
    kind = (re.search(r"^DeviceType=(.*)", t, re.M) or [0, "mouse"])[1]
    ids = [(b, i.upper()) for b, i in re.findall(r"(usb|bluetooth):046d:([0-9a-f]{4})", match)]
    # The same product's USB ids lead to its definition.
    known = {d for _, i in ids for d in by_usb.get(f"046D:{i}", ())}
    for _, i in ids:
        if i[0] not in "4B":
            continue
        model = re.sub(r"^Logitech ", "", name)
        if i in rows and rows[i][1] != model:
            model, known = f"{rows[i][1]} or {model}", set()
        rows[i] = ("Logitech", model, kind if kind in ("mouse", "keyboard") else "other", next(iter(known)) if len(known) == 1 else "")
(ROOT / "wireless.tsv").write_text("".join(f"046D\t{i}\t" + "\t".join(r) + "\n" for i, r in sorted(rows.items())), encoding="utf-8", newline="\n")
print(len(rows), "ids,", sum(bool(r[3]) for r in rows.values()), "with a definition")
