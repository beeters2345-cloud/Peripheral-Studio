"""Read-only HID survey.

Enumerates HID interfaces for the given VID:PID pairs and reads each interface's
report descriptor (reconstructed by Windows from preparsed data). Nothing is
written to any device: no output, feature or control reports are sent.

Usage: .venv\\Scripts\\python -I tools\\hid_survey.py 258a:010c 1532:008f [--json out.json]
"""
import json
import sys

import hid

# Main item tags (bits 7..2 of prefix with type=Main)
MAIN = {0x80: "Input", 0x90: "Output", 0xB0: "Feature", 0xA0: "Collection", 0xC0: "End Collection"}
GLOBAL = {0x04: "Usage Page", 0x14: "Logical Min", 0x24: "Logical Max", 0x74: "Report Size",
          0x84: "Report ID", 0x94: "Report Count"}
LOCAL = {0x08: "Usage", 0x18: "Usage Min", 0x28: "Usage Max"}


def summarize(desc: bytes):
    """Walk the descriptor and return report sizes per (type, report id)."""
    i, state, reports, pages = 0, {"size": 0, "count": 0, "id": 0, "page": 0}, {}, []
    top_usage = None
    while i < len(desc):
        prefix = desc[i]
        size = (0, 1, 2, 4)[prefix & 3]
        data = int.from_bytes(desc[i + 1:i + 1 + size], "little") if size else 0
        tag = prefix & 0xFC
        if tag == 0x04:
            state["page"] = data
            pages.append(data)
        elif tag == 0x74:
            state["size"] = data
        elif tag == 0x94:
            state["count"] = data
        elif tag == 0x84:
            state["id"] = data
        elif tag == 0x08 and top_usage is None:
            top_usage = (state["page"], data)
        elif tag in (0x80, 0x90, 0xB0):
            key = (MAIN[tag], state["id"])
            reports[key] = reports.get(key, 0) + state["size"] * state["count"]
        i += 1 + size
    return {
        "usage_pages": sorted({f"0x{p:04X}" for p in pages}),
        "reports": {f"{t} id={rid}": f"{bits // 8} bytes" for (t, rid), bits in sorted(reports.items())},
    }


def main(argv):
    pairs = [tuple(int(x, 16) for x in a.split(":")) for a in argv if ":" in a]
    out_path = argv[argv.index("--json") + 1] if "--json" in argv else None
    result = []
    for vid, pid in pairs:
        for d in sorted(hid.enumerate(vid, pid), key=lambda d: (d["interface_number"], d["usage_page"], d["usage"])):
            entry = {
                "vid_pid": f"{vid:04X}:{pid:04X}",
                "interface": d["interface_number"],
                "usage_page": f"0x{d['usage_page']:04X}",
                "usage": f"0x{d['usage']:04X}",
                "product": d["product_string"],
                "manufacturer": d["manufacturer_string"],
                "release": f"0x{d['release_number']:04X}",
                "path_tail": d["path"].decode(errors="replace").split("#")[1] if b"#" in d["path"] else "",
            }
            dev = hid.device()
            try:
                dev.open_path(d["path"])  # opening sends nothing to the device
                desc = bytes(dev.get_report_descriptor())
                entry["descriptor_len"] = len(desc)
                entry["descriptor_hex"] = desc.hex()
                entry.update(summarize(desc))
            except Exception as e:  # keyboards/mice are often opened exclusively by Windows
                entry["open_error"] = str(e)
            finally:
                dev.close()
            result.append(entry)
            print(f"{entry['vid_pid']} if{entry['interface']} page={entry['usage_page']} usage={entry['usage']}"
                  f" {entry.get('reports', entry.get('open_error'))}")
    if out_path:
        with open(out_path, "w", encoding="utf-8") as f:
            json.dump(result, f, indent=2)
        print("wrote", out_path)


if __name__ == "__main__":
    main(sys.argv[1:])
