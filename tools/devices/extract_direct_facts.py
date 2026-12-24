"""Extracts the facts gen_direct.py needs from the Phase 1 research database.

Only facts leave the database: product names, USB ids, interfaces, and which light number belongs
to which key or zone. No drawing, picture, code or measured layout of another project is taken.
Vendor files (iCUE, Synapse, G HUB, ...) are never used here.

Run: python tools/devices/extract_direct_facts.py <path to research/db/hardware.sqlite>
"""
import json, sqlite3, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).parent))
from direct_table import DEVICES  # noqa: E402

db = sqlite3.connect(f"file:{sys.argv[1]}?mode=ro", uri=True)
shared = {k for (k,) in db.execute("select vid||':'||pid from identity where bus='usb' group by vid,pid having count(distinct device_id)>1")}
out = {}
for did in sorted(DEVICES):
    row = db.execute("select model, kind, (select name from manufacturer m where m.id=manufacturer_id) from device where id=?", (did,)).fetchone()
    if not row:
        sys.exit(f"unknown device {did}")
    ids = {}
    for vid, pid, conn in db.execute("select vid, pid, connection from identity where device_id=? and bus='usb'", (did,)):
        ids.setdefault(f"{vid}:{pid}".upper(), set()).add(conn or "unspecified")
    usb = []
    for k, conns in sorted(ids.items()):
        if "bootloader" in conns:
            continue
        c = "wired" if "wired" in conns else "receiver" if "receiver" in conns else "bluetooth" if "bluetooth" in conns else "wired"
        usb.append({"id": k, "connection": c, "stated": sorted(conns - {"unspecified"}), "shared": k in shared or k.lower() in shared})
    src = DEVICES[did].get("map")
    lights = None
    if src:
        owner, name = src
        r = db.execute("select id, name from layout where device_id=? and name like ? and index_grade='C' and units in ('grid','matrix') order by led_count desc", (owner, name + "%")).fetchone()
        if not r:
            sys.exit(f"{did}: no graded layout {src}")
        lights = {"source": r[1], "lights": [list(x) for x in db.execute("select idx, label, x, y from led where layout_id=? order by idx", (r[0],))]}
    out[did] = {"vendor": row[2], "model": row[0], "kind": row[1], "usb": usb, "map": lights}
p = ROOT / "research/devices/direct-facts.json"
p.write_text("{\n" + ",\n".join(f" {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}" for k, v in out.items()) + "\n}\n", encoding="utf-8", newline="\n")
print(len(out), "devices ->", p.name)
