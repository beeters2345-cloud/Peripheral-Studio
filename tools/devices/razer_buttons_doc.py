"""Writes the model table in research/devices/razer-remapping.md from the registry export.

    cargo run -p ps-remap --example models_json > app/src/dev/mice.generated.json
    python tools/devices/razer_buttons_doc.py
"""
import json
import pathlib

root = pathlib.Path(__file__).resolve().parents[2]
mice = json.loads((root / "app/src/dev/mice.generated.json").read_text(encoding="utf8"))
defs = {p.stem: json.loads(p.read_text(encoding="utf8")) for p in (root / "crates/ps-devices/devices").rglob("razer-*.json")}
doc = root / "research/devices/razer-remapping.md"
SHORT = {"protocol_verified": "protocol verified", "hardware_verified": "hardware verified", "simulation_tested": "simulation tested"}

rows = ["| Model | USB ids | Buttons: cable | Buttons: receiver | Buttons: Bluetooth | Controls | On-board settings | Sources |", "|---|---|---|---|---|---|---|---|"]
none = []
for m in mice:
    d = defs.get(m["id"], {})
    name = d.get("model", m["id"])
    if m["best"] == "unsupported":
        none.append(name)
        continue
    ids = ", ".join(f"{u['pid'].removeprefix('0x').upper()} {u['connection']}" for u in d.get("usb", []))
    ev = [SHORT.get(m["evidence"].get(c), m["evidence"].get(c, "–")) for c in ("wired", "receiver", "bluetooth")]
    rows.append(f"| {name} | {ids} | {' | '.join(ev)} | {len(m['controls'])}{' (three plates)' if m['panels'] else ''} | {', '.join(s.replace('_', ' ') for s in m['settings']) or '–'} | {'; '.join(s.split(' (')[0] for s in m['sources'])} |")
text = "\n".join(rows) + f"\n\nNo confirmed button commands ({len(none)}): " + ", ".join(sorted(set(none))) + ".\n"
a, b = "<!-- models -->\n", "<!-- /models -->"
t = doc.read_text(encoding="utf8")
doc.write_text(t[: t.index(a) + len(a)] + text + t[t.index(b):], encoding="utf8", newline="\n")
print(len(rows) - 2, "with buttons,", len(none), "without")
