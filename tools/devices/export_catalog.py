"""Writes crates/ps-devices/catalog.tsv: names for USB devices Peripheral Studio cannot control.

    python tools/devices/export_catalog.py <research folder>

Built only from sources that may be redistributed with their notice (THIRD_PARTY_NOTICES.md):
* the USB ID Repository's usb.ids, used under the XFree86 1.0 licence it offers;
* libratbag's device files (MIT);
* rivalcfg's device files (WTFPL).
Every other device shows the name it reports over USB. Which kind of device a name means is decided
here, from the words in the name. `shared` lists ids this project has seen on more than one
product: they carry no name, so that nothing is guessed. `laptop` ids carry no name either.
"""
import ast, collections, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/ps-devices/catalog.tsv"
SRC = Path(sys.argv[1]) / "external/phase1"
# Makers whose keyboards, mice and mousepads are worth naming, and how the name is written.
VENDORS = {"1532": "Razer", "1B1C": "Corsair", "0B05": "ASUS", "1038": "SteelSeries", "046D": "Logitech", "2516": "Cooler Master", "1E7D": "Roccat",
           "1E71": "NZXT", "046A": "Cherry", "04D9": "Holtek", "0951": "HyperX", "03F0": "HP", "187C": "Alienware", "09DA": "A4Tech", "1044": "Gigabyte",
           "264A": "Thermaltake", "17EF": "Lenovo", "413C": "Dell", "045E": "Microsoft", "3842": "EVGA",
           "10F5": "Turtle Beach", "0738": "Mad Catz", "24F0": "Das Keyboard", "1EA7": "SHARKOON", "056E": "Elecom", "047D": "Kensington", "1462": "MSI", "31E3": "Wooting", "3434": "Keychron"}
SHARED = """0414:7A3F 046D:C51A 046D:C531 046D:C53A 046D:C541 046D:C545 0483:5750 048D:CE00 05AC:024F 0B05:1854 0B05:1866 0B05:1869 0B05:189E
0B05:19B6 0B05:1ABE 0B05:1ACE 0B05:1B4C 0C45:800A 0DB0:0076 1462:1601 1462:3FA4 187C:0550 187C:0551 1B1C:0A3E 1B1C:0C15 1B1C:0C2E 1B1C:0C2F
1B1C:1B65 1B1C:1B66 20A0:422D 258A:0029 258A:010C 258A:1007 3151:4003 3151:4010 3151:4011 3151:4015 3151:5029 3151:502B 3151:5030 3554:FA09
4B42:1225 F2E7:1226""".split()
KINDS = [
    ("receiver", r"receiver|dongle"),
    ("laptop", r"\bblade\b|laptop"),
    ("other", r"headset|headphone|audio|sound|speaker|webcam|camera|quickcam|microphone|\bmic\b|joystick|wheel|gamepad|controller|remote|hub\b|keyboard hub|gaming pad|bluetooth (adapter|hci)|printer|scanner|kraken|siberia|nommo|leviathan|seiren|firestorm"),
    ("mousepad", r"mouse ?(pad|mat)|firefly|goliathus|sphex"),
    ("keyboard", r"keyboard|keypad|blackwidow|huntsman|ornata|cynosa|deathstalker|deathadder.*keyboard|anansi|lycosa|tarantula|arctosa|nostromo|orbweaver|tartarus|\bk\d\d\b|strafe|vengeance k|apex|ryos|isku|suora|vulcan|\bg\d{2} "),
    ("mouse", r"mouse|mice|trackball|deathadder|mamba|naga|basilisk|viper|abyssus|lancehead|orochi|taipan|imperator|copperhead|diamondback|krait|salmosa|ouroboros|atheris|rival|sensei|kinzu|\bkana\b|kone|savu|pyra|nyth|kova|lua|harpoon|scimitar|glaive|ironclaw|katar|sabre|nightsword|dark core|m65|m95"),
]


def kind(name):
    n = name.lower()
    return next((k for k, rx in KINDS if re.search(rx, n)), None)


rows, count = {}, collections.Counter()


def add(vid, pid, vendor, name, k, source):
    key = f"{vid}:{pid}"
    if key in rows or key in SHARED or not name:
        return
    name = " ".join(re.sub(r"\[.*?\]|\((wired|wireless|receiver|dongle)\)", " ", name, flags=re.I).split())
    if vendor and name.lower().startswith(vendor.lower() + " "):
        name = name[len(vendor) + 1:]
    if k == "laptop":
        vendor, name = "", ""
    elif len(name) < 3 or re.match(r"RZ\d\d-", name) or re.fullmatch(r"(usb |wireless |optical |gaming |laser |hid |multimedia )*(mouse|keyboard|receiver|device)", name.lower()):
        return
    rows[key] = (vid, pid, "", k, vendor, name)
    count[source] += 1


# libratbag and rivalcfg first: their names are the products' own.
for f in sorted((SRC / "libratbag/data/devices").glob("*.device")):
    t = f.read_text(encoding="utf-8")
    name, match = re.search(r"^Name=(.*)", t, re.M)[1], re.search(r"^DeviceMatch=(.*)", t, re.M)[1]
    k = (re.search(r"^DeviceType=(.*)", t, re.M) or [0, "mouse"])[1]
    for m in re.findall(r"usb:([0-9a-f]{4}):([0-9a-f]{4})", match):
        vid, pid = m[0].upper(), m[1].upper()
        if vid == "046D" and pid[0] in "4B":
            continue  # a wireless id, see export_wireless.py
        add(vid, pid, VENDORS.get(vid, name.split()[0]), name, k if k in ("mouse", "keyboard") else "other", "libratbag")
for f in sorted((SRC / "rivalcfg/rivalcfg/devices").glob("*.py")):
    for node in ast.walk(ast.parse(f.read_text(encoding="utf-8"))):
        if isinstance(node, ast.Dict):
            d = {k.value: v.value for k, v in zip(node.keys, node.values) if isinstance(k, ast.Constant) and isinstance(v, ast.Constant)}
            if {"name", "vendor_id", "product_id"} <= set(d):
                add(f"{d['vendor_id']:04X}", f"{d['product_id']:04X}", "SteelSeries", d["name"], "mouse", "rivalcfg")
vid = None
for l in (SRC / "hwdata/usb.ids").read_text(encoding="utf-8", errors="replace").splitlines():
    if l.startswith("C "):
        break
    if m := re.match(r"([0-9a-f]{4})  ", l):
        vid = m[1].upper()
    elif vid in VENDORS and (m := re.match(r"\t([0-9a-f]{4})  (.+)", l)):
        k = kind(m[2])
        if k in ("keyboard", "mouse", "mousepad", "receiver", "laptop") or k == "other" and vid in ("1532", "1038", "1B1C", "1E7D", "0951"):
            add(vid, m[1].upper(), VENDORS[vid], m[2], k, "usb.ids")
for key in SHARED:
    v, p = key.split(":")
    rows[key] = (v, p, "shared", "other", "", "")
OUT.write_text("".join("\t".join(r) + "\n" for _, r in sorted(rows.items())), encoding="utf-8", newline="\n")
print(len(rows), OUT.stat().st_size, dict(count))
