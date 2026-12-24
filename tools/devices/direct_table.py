"""Which driver each experimental direct-colour device uses, and its lights.

`driver` and `opts` are explained in crates/ps-drivers/src/direct. `control` is
(interface, usage page, usage); interface None = whichever interface has that page, page 0 = the
interface's only vendor-defined collection, usage 0 = any usage. The light number of
each key comes from light_numbers.py. `zones` lists (light number, name, place on the drawing).
"""
ANY_IF = 0xFFFF
DEVICES = {}


def add(ids, **kw):
    for i in ids.split():
        assert i not in DEVICES, i
        DEVICES[i] = dict(kw)


# ---- ASUS ------------------------------------------------------------------------------------
ASUS_KEYS = dict(driver="asus_keys", control=(1, 0xFF00, 1), wireless=True, frame_ms=50)
add("asus-rog-falchion", form="65", **ASUS_KEYS)
for d in "asus-rog-strix-flare asus-rog-strix-flare-cod asus-rog-strix-flare-pnk-ltd asus-rog-strix-scope asus-rog-strix-scope-rx".split():
    add(d, form="full", **ASUS_KEYS)
for d in "asus-rog-strix-scope-tkl asus-rog-strix-scope-tkl-pnk-ltd asus-rog-strix-scope-nx-tkl-moonlight-white asus-rog-strix-scope-rx-tkl".split():
    add(d, form="tkl", bar="bottom", **ASUS_KEYS)
LW = [(0, "Logo", "logo"), (1, "Scroll wheel", "wheel")]
LWU = LW + [(2, "Underglow", "under")]
AM = dict(driver="asus_mouse", control=(0, 0xFF01, 0), wireless=True, frame_ms=50)
AM2 = dict(AM, control=(2, 0xFF01, 0))
add("asus-rog-gladius-ii-core asus-rog-keris asus-rog-chakram-core asus-rog-strix-impact-ii asus-rog-strix-impact-ii-moonlight-white", zones=LW, **AM)
add("asus-rog-chakram", zones=LW + [(2, "Front", "front")], **AM)
add("asus-rog-pugio-ii asus-rog-strix-impact-ii-electro-punk", zones=LWU, **AM)
add("asus-gladius-ii-origin asus-rog-pugio", zones=LWU, **AM2)
add("asus-gladius-ii-pnk-ltd", zones=LWU, opts={"gap": 1}, **AM2)
add("asus-strix-impact asus-tuf-gaming-m3-gen-ii", zones=[(0, "Logo", "logo")], **AM2)
AD = dict(driver="asus_mouse_direct", control=(0, 0xFF01, 0), wireless=True, frame_ms=50)
add("asus-rog-keris-wireless-aimpoint", zones=[(0, "Logo", "logo")], **AD)
add("asus-rog-strix-impact-iii", zones=LW, **AD)
add("asus-rog-spatha-x", zones=LW + [(2, "Underglow 1", "side1"), (3, "Underglow 2", "side2"), (4, "Underglow 3", "side3")], **AD)
add("asus-rog-chakram-x", zones=[(i, f"Underglow {i + 1}", f"edge{i}/7") for i in range(7)] + [(7, "Logo", "logo"), (8, "Scroll wheel", "wheel")], **AD)
add("asus-rog-throne asus-rog-throne-qi", driver="asus_stand", control=(0, 0, 0), zones=[(i, f"Base light {i + 1}", f"u{i}/18") for i in range(18)])
add("asus-rog-balteus asus-rog-balteus-qi", driver="asus_mat", control=(ANY_IF, 0xFF06, 1), zones=[(i, f"Edge light {i + 1}", f"u{i}/15") for i in range(15)])
add("asus-rog-aura-terminal", driver="asus_terminal", control=(ANY_IF, 0, 0), zones=[(0, "Logo", "whole")])

# ---- Logitech --------------------------------------------------------------------------------
LM = dict(driver="logitech_zones", control=(1, 0xFF00, 2), alt=[(2, 0xFF00, 2)], wireless=True, frame_ms=50)
PL = [(1, "Primary lighting", "wheel"), (2, "Logo", "logo")]
add("logitech-g303-daedalus-apex logitech-g403-hero logitech-g403-prodigy-gaming-mouse logitech-g502-hero-gaming-mouse logitech-g502-proteus-spectrum-gaming-mouse logitech-g502-wireless-gaming-mouse logitech-g703-hero-wireless-gaming-mouse logitech-g703-wireless-gaming-mouse logitech-g900-wireless-gaming-mouse logitech-g903-wireless-gaming-mouse", zones=PL, **LM)
add("logitech-g-pro-gaming-mouse logitech-g203-prodigy", zones=[(2, "Logo", "logo")], drop=["046D:C092", "046D:C09D"], **LM)
add("logitech-g633-gaming-headset logitech-g635-gaming-headset logitech-g733-gaming-headset logitech-g933-lightsync-headset logitech-g935-gaming-headset",
    driver="logitech_zones", control=(3, 0xFF43, 0x0202), wireless=True, frame_ms=50, opts={"by_index": 1}, zones=[(0, "Logo", "cups"), (1, "Light strip", "strip")])
add("logitech-g213", driver="logitech_zones", control=(1, 0xFF43, 0x0602), frame_ms=50, opts={"by_index": 1}, form="zones",
    zones=[(1, "Left area", "0,6"), (2, "Middle area", "6,5"), (3, "Right area", "11,4"), (4, "Arrows and navigation", "15.25,3"), (5, "Number pad", "18.5,4")])
add("logitech-g413 logitech-g513", driver="logitech_per_key", control=(1, 0xFF43, 0x0602), form="full", frame_ms=50)
add("logitech-g910", driver="logitech_per_key", control=(1, 0xFF43, 0x0602), form="full", frame_ms=50,
    extra_note="The G keys and logos are drawn nowhere: how this model numbers them is not certain.")
add("logitech-pro", driver="logitech_per_key", control=(1, 0xFF43, 0x0602), form="tkl", frame_ms=50)
V2 = dict(driver="logitech_per_key_v2", control=(1, 0xFF43, 0x0602), alt=[(2, 0xFF00, 2)], shift=-3, frame_ms=66)
add("logitech-g815-rgb-mechanical-gaming-keyboard logitech-g813-rgb-mechanical-gaming-keyboard logitech-g915-wireless-rgb-mechanical-gaming-keyboard", form="full", drop=["046D:C541", "046D:407C"], **V2)
add("logitech-g915tkl-wireless-rgb-mechanical-gaming-keyboard", form="tkl", drop=["046D:C545", "046D:408E", "046D:B35F"], **V2)

# ---- Corsair ---------------------------------------------------------------------------------
CK = dict(driver="corsair_legacy_keyboard", control=(1, 0xFFC2, 4))
for d in "corsair-k65-lux-rgb corsair-k65-rgb corsair-k65-rgb-rapidfire".split():
    add(d, form="tkl", **CK)
for d in "corsair-k70-lux corsair-k70-rgb corsair-k70-rgb-rapidfire corsair-strafe corsair-strafe-red".split():
    add(d, form="full", **CK)
for d in "corsair-k68-red corsair-k68-red-shadow corsair-k68-rgb corsair-k70-rgb-mk-2 corsair-k70-rgb-mk-2-low-profile corsair-k70-rgb-mk-2-se corsair-strafe-mk-2".split():
    add(d, form="full", opts={"special": 1}, **CK)
add("corsair-k95-rgb", form="full", opts={"tail": 48}, **CK)
add("corsair-k95-rgb-platinum corsair-k95-rgb-platinum-se", form="full", opts={"special": 1, "tail": 48}, **CK)
CM = dict(driver="corsair_legacy_mouse", control=(1, 0xFFC2, 4))
add("corsair-glaive-rgb corsair-glaive-rgb-pro", zones=[(2, "Logo", "logo"), (6, "Front", "front"), (1, "Light edge", "under")], **CM)
add("corsair-harpoon-rgb corsair-harpoon-rgb-pro", zones=[(3, "Logo", "logo")], **CM)
add("corsair-ironclaw-rgb", zones=[(2, "Logo", "logo"), (4, "Scroll wheel", "wheel")], **CM)
add("corsair-m65-rgb-elite", zones=[(4, "Scroll wheel", "wheel"), (3, "DPI indicator", "dpi"), (2, "Logo", "logo")], **CM)
add("corsair-m65 corsair-m65-pro", zones=[(1, "Scroll wheel", "wheel"), (3, "DPI indicator", "dpi"), (2, "Logo", "logo")], **CM)
add("corsair-nightsword", zones=[(2, "Rear logo", "logo"), (6, "Rear", "under"), (1, "Front right", "frontr"), (4, "Scroll wheel", "wheel")], **CM)
SCI = [(2, "Logo", "logo"), (3, "Side bar", "side1"), (5, "Side keys", "side2"), (1, "Front", "front"), (4, "Scroll wheel", "wheel")]
add("corsair-scimitar-rgb corsair-scimitar-pro-rgb corsair-scimitar-elite-rgb", zones=SCI, drop=["1B1C:1BDB", "1B1C:1BE3"], **CM)
add("corsair-mm800-rgb-polaris", driver="corsair_legacy_strip", control=(ANY_IF, 0xFFC2, 4), opts={"kind": 4}, zones=[(i, f"Edge light {i + 1}", f"u{i}/15") for i in range(15)])
add("corsair-st100-rgb", driver="corsair_legacy_strip", control=(ANY_IF, 0xFFC2, 4), opts={"kind": 3}, zones=[(i, "Logo" if i == 4 else f"Base light {i + 1 if i < 4 else i}", "whole-mid" if i == 4 else f"u{i if i < 4 else i - 1}/8") for i in range(9)])
B = dict(driver="corsair_bragi", control=(1, 0xFF42, 1), wireless=True, frame_ms=50)
add("corsair-k55-rgb-pro-xt", form="full", opts={"endpoint": 1, "lights": 137}, **B)
add("corsair-k57-rgb", form="full", opts={"endpoint": 1, "lights": 137}, **B)
for d in "corsair-k60-rgb-pro corsair-k60-rgb-pro-low-profile corsair-k60-rgb-pro-se".split():
    add(d, form="full", opts={"endpoint": 1, "lights": 123}, **B)
add("corsair-k70-rgb-pro", form="full", opts={"packet": 129}, **B)
add("corsair-k70-pro-opx-white", form="full", opts={"packet": 1025, "endpoint": 34}, **B)
add("corsair-k100-mx-red", form="full", opts={"packet": 1025, "endpoint": 34}, **B)
add("corsair-dark-core-rgb-pro-se", zones=[(0, "Scroll wheel", "wheel")] + [(i, f"Side light {i}", f"side{i}") for i in range(1, 5)] + [(5, "Rear left", "rearl"), (6, "Logo", "logo"), (7, "Rear right", "rearr"), (8, "DPI light 1", "dpi1"), (9, "DPI light 2", "dpi2"), (10, "DPI light 3", "dpi3"), (11, "Indicator", "ind")], **B)
add("corsair-harpoon-wireless", zones=[(0, "Indicator", "dpi"), (1, "Logo", "logo")], **B)
add("corsair-ironclaw-wireless corsair-ironclaw-wireless-se", zones=[(0, "Logo", "logo"), (1, "Scroll wheel", "wheel"), (2, "Buttons", "front"), (3, "Side light 1", "side1"), (4, "Side light 2", "side2"), (5, "Side light 3", "side3")], **B)
add("corsair-katar-pro corsair-katar-pro-xt corsair-katar-pro-v2", zones=[(0, "Scroll wheel", "wheel"), (1, "DPI indicator", "dpi")], **B)
add("corsair-m55-rgb-pro", zones=[(0, "Middle", "dpi"), (1, "Logo", "logo")], **B)
add("corsair-m65-rgb-ultra-wired", zones=[(0, "Logo", "logo"), (1, "Scroll wheel", "wheel"), (2, "Indicator", "dpi")], **B)
add("corsair-m65-rgb-ultra-wireless", zones=[(0, "Logo", "logo"), (1, "DPI indicator", "dpi")], **B)
add("corsair-m75-gaming-mouse", zones=[(0, "Logo", "logo"), (1, "Scroll wheel", "wheel")], **B)
add("corsair-m75-wireless", zones=[(0, "Logo", "logo"), (1, "Rear", "under")], **B)
add("corsair-mm700 corsair-mm700-3xl", zones=[(0, "Zone 1", "u0/3"), (1, "Zone 2", "u1/3"), (2, "Zone 3", "u2/3")], **B)
add("corsair-void-pro-usb corsair-void-pro-wireless", driver="corsair_void", control=(ANY_IF, 0xFFC5, 1), wireless=True, frame_ms=60, zones=[(0, "Left ear cup", "cupl"), (1, "Right ear cup", "cupr")])

# ---- SteelSeries -----------------------------------------------------------------------------
add("steelseries-aerox-3-wired steelseries-aerox-3-wireless-wired steelseries-aerox-5-wired steelseries-aerox-5-wireless-wired steelseries-aerox-9-wireless-wired steelseries-aerox-3-cs2-dragon-lore-edition-wireless-wired",
    driver="steelseries_aerox", control=(3, 0xFFC0, 1), zones=[(0, "Front", "front"), (1, "Middle", "mid"), (2, "Rear", "under")])
add("steelseries-rival-5", driver="steelseries_rival5", control=(0, 0xFFC0, 1),
    zones=[(0, "Scroll wheel", "wheel")] + [(1 + 2 * i + s, f"{'Right' if s else 'Left'} {i + 1}", f"{'r' if s else 'l'}{i}/4") for i in range(4) for s in (0, 1)] + [(9, "Logo", "logo")])
add("steelseries-rival-3", driver="steelseries_rival3", control=(3, 0, 0), zones=[(0, "Front", "front"), (1, "Middle", "mid"), (2, "Rear", "under"), (3, "Logo", "logo")])
add("steelseries-rival-100 steelseries-rival-106 steelseries-rival-110", driver="steelseries_rival100", control=(0, 0, 0), zones=[(0, "Lighting", "logo")])
add("steelseries-rival-300", driver="steelseries_rival300", control=(0, 0, 0), zones=[(0, "Logo", "logo"), (1, "Scroll wheel", "wheel")])
add("steelseries-rival-310 steelseries-rival-310-cs-go-howl-edition steelseries-rival-310-pubg-edition steelseries-sensei-310 steelseries-sensei-ten steelseries-sensei-ten-cs-go-neon-rider-edition",
    driver="steelseries_sensei", control=(0, 0, 0), zones=[(0, "Logo", "logo"), (1, "Scroll wheel", "wheel")])
add("steelseries-apex-3-tkl", driver="steelseries_apex3", control=(1, 0xFFC0, 1), form="zones", zones=[(i, f"Zone {i + 1}", f"{i * 2.28:.2f},2.28") for i in range(8)])
add("steelseries-apex-m750", driver="steelseries_apex_m750", control=(2, 0, 0), form="full")

# ---- HyperX ----------------------------------------------------------------------------------
HF = dict(driver="hyperx_frame", control=(3, 0, 0))
for d in "hyperx-alloy-elite-2 hyperx-alloy-elite-2-hp".split():
    add(d, form="full", opts={"start": 9, "packets": 9}, **HF)
add("hyperx-alloy-origins", form="full", opts={"start": 9, "packets": 9}, **HF)
for d in "hyperx-alloy-origins-60 hyperx-alloy-origins-60-hp".split():
    add(d, form="60", opts={"start": 5, "packets": 5}, **HF)
add("hyperx-alloy-origins-65-hp", form="65", opts={"start": 5, "packets": 5}, **HF)
add("hyperx-pulsefire-mat hyperx-pulsefire-mat-rgb-mouse-pad-xl", driver="hyperx_frame", control=(1, 0xFF90, 0xFF00), opts={"start": 2, "packets": 1}, zones=[(0, "Bottom left", "bl"), (1, "Top right", "tr")])
add("hyperx-pulsefire-haste", driver="hyperx_haste", control=(3, 0xFF90, 0), zones=[(0, "Scroll wheel", "wheel")])
R7 = dict(driver="hyperx_report07_keys", control=(2, 0xFF01, 1), frame_ms=50, form="full")
add("hyperx-alloy-fps-rgb", **R7)
add("hyperx-alloy-elite-rgb", opts={"bar": 1}, move=(150, 171, 256), **R7)
HM = dict(driver="hyperx_mouse_colour", control=(1, 0xFF01, 1))
add("hyperx-pulsefire-core hyperx-pulsefire-core-hp hyperx-pulsefire-fps-pro", zones=[(0, "Logo", "logo")], **HM)
add("hyperx-pulsefire-raid", zones=[(0, "Scroll wheel", "wheel"), (1, "Logo", "logo")], **HM)
add("hyperx-pulsefire-surge hyperx-pulsefire-surge-hp", driver="hyperx_surge", control=(1, 0xFF01, 1), zones=[(i, f"Ring light {i + 1}", f"edge{i}/31") for i in range(31)] + [(32, "Logo", "logo")])

# ---- Others ----------------------------------------------------------------------------------
add("cooler-master-mm711", driver="cooler_master_mm711", control=(1, 0xFF00, 1), zones=[(0, "Scroll wheel", "wheel"), (1, "Logo", "logo")])
for d in "evga-z15-keyboard evga-z20-keyboard".split():
    add(d, driver="evga_keyboard", control=(1, 0x0008, 0x004B), frame_ms=50, form="full")
RC = dict(control=(3, 0xFF01, 1), frame_ms=50)
add("roccat-burst-core", driver="roccat_strip", zones=[(0, "Scroll wheel", "wheel")], **RC)
add("roccat-burst-pro", driver="roccat_strip", zones=[(0, "Scroll wheel", "wheel"), (1, "Logo", "logo")], **RC)
add("roccat-kone-pro", driver="roccat_strip", zones=[(0, "Left button", "btnl"), (1, "Right button", "btnr")], **RC)
add("roccat-kone-aimo roccat-kone-aimo-16k", driver="roccat_kone_aimo", control=(0, 0x000B, 0), frame_ms=50,
    zones=[(0, "Scroll wheel", "wheel")] + [(i, f"Left light {i}", f"l{i - 1}/5") for i in range(1, 5)] + [(i, f"Right light {i - 4}", f"r{i - 5}/5") for i in range(5, 9)] + [(9, "Left light 5", "l4/5"), (10, "Right light 5", "r4/5")])
add("roccat-kone-xp", driver="roccat_kone_xp", zones=[(i, n, p) for i, (n, p) in enumerate(
    [(f"{a} {b}", f"bar{c}{'t' if b == 'top' else 'b'}") for c, a in enumerate(["Left bar", "Second left bar", "Third left bar", "Centre left bar"]) for b in ("top", "bottom")]
    + [("Centre left", "cl"), ("Centre right", "cr")]
    + [(f"{a} {b}", f"bar{c}{'t' if b == 'top' else 'b'}") for c, a in [(4, "Centre right bar"), (5, "Third right bar"), (6, "Second right bar"), (7, "Right bar")] for b in ("top", "bottom")]
    + [("Scroll wheel", "wheel"), ("Profile button", "dpi")])], **RC)
