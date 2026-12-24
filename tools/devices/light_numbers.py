"""Which light number belongs to which key, for keyboards on the shared direct-colour drivers.

Written for this project. Nothing here is a copied table: each keyboard family numbers its lights
by a rule, and this file states the rule.

* `usage`: the light number is the key's usage in the USB HID keyboard page, plus an offset.
  The usages are those of the public USB-IF HID Usage Tables.
* `grid`: the lights are wired as a grid. Light number = start of the line + step x position.
  Each line below lists the keys it passes, in reading order; `.` is a position without a light.

Which rule a model follows, and the few numbers outside it (logos, light bars), were checked
against several independent open-source projects and are facts about the hardware. See
docs/licensing-decisions.md. `ISO1` is the extra key beside the left Shift of European boards,
`ISO2` the one beside their Enter; `JP..` are the extra keys of Japanese boards.
"""

import re

# token -> name used by the generator
FULL = {"Caps": "CapsLock", "LSh": "Left Shift", "RSh": "Right Shift", "LCt": "Left Ctrl", "RCt": "Right Ctrl", "LWi": "Left Win", "RWi": "Right Win",
        "LAl": "Left Alt", "RAl": "Right Alt", "Spc": "Space", "Bks": "Backspace", "Ent": "Enter", "Prt": "Print Screen", "Scr": "Scroll Lock",
        "Pau": "Pause Break", "PgU": "Page Up", "PgD": "Page Down", "Up": "Up Arrow", "Dn": "Down Arrow", "Lt": "Left Arrow", "Rt": "Right Arrow",
        "NLk": "NumLock", "Prev": "Media Previous", "Play": "Media Play/Pause", "Next": "Media Next", "Stop": "Media Stop", "Mute": "Media Mute",
        "Bri": "Brightness", "Lock": "Windows Lock", "VolU": "Volume Up", "VolD": "Volume Down", "LSpc": "LSpace", "RSpc": "RSpace"}
for _k in "0123456789/*-+.":
    FULL["N" + _k] = "Num " + _k
FULL["NEn"] = "Num Enter"
FULL["PERIOD"] = "."


def grid(step, lines):
    """{first light: "key key . key"} -> {light: key}."""
    out = {}
    for start, keys in lines.items():
        for i, k in enumerate(keys.split()):
            if k != ".":
                n = start + step * i
                assert n not in out, (n, k)
                out[n] = FULL.get(k, k)
    return out


def row(start, keys):
    return grid(1, {start: keys})


def usage(offset=0, modifiers=None, without=()):
    """USB HID keyboard page: letters 04.., digits 1E.., then the order of the standard."""
    page = {0x04: "A B C D E F G H I J K L M N O P Q R S T U V W X Y Z", 0x1E: "1 2 3 4 5 6 7 8 9 0 Ent Esc Bks Tab Spc - = [ ] \\ ISO2 ; ' ` , PERIOD / Caps",
            0x3A: "F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Prt Scr Pau Insert Home PgU Delete End PgD Rt Lt Dn Up",
            0x53: "NLk N/ N* N- N+ NEn N1 N2 N3 N4 N5 N6 N7 N8 N9 N0 N. ISO1 Menu"}
    out = {}
    for start, keys in page.items():
        out.update({n + offset: k for n, k in row(start, keys).items() if k not in without})
    first = 0xE0 if modifiers is None else modifiers
    out.update(row(first, "LCt LSh LAl LWi RCt RSh RAl"))
    return out


# Japanese keys of keyboards whose lights are numbered by plain HID usage.
JP_USAGE = {"ro": 0x87, "kana": 0x88, "yen": 0x89, "henkan": 0x8A, "muhenkan": 0x8B}
# Corsair's older boards: free places of their 12-step grid that the Japanese versions fill.
JP_CORSAIR = {"yen": 19, "muhenkan": 41, "henkan": 65, "kana": 77, "ro": 138}


def japanese(did, driver):
    """Light numbers of the extra keys of a Japanese board, where the numbering rule covers them."""
    if driver == "logitech_per_key":
        return JP_USAGE
    return JP_CORSAIR if driver == "corsair_legacy_keyboard" else {}

# ASUS ROG: columns of 8, six keys down each column.
ASUS_FULL = grid(8, {
    0: "Esc . . F1 F2 F3 F4 . F5 F6 F7 F8 F9 F10 F11 F12 Prt Scr Pau",
    1: "` . 1 2 3 4 5 6 7 8 9 0 - = . Bks Insert Home PgU NLk N/ N* N-",
    2: "Tab . Q W E R T Y U I O P [ ] . \\ Delete End PgD N7 N8 N9 N+",
    3: "Caps . A S D F G H J K L ; ' ISO2 . Ent . . . N4 N5 N6",
    4: "LSh ISO1 Z X C V B N M , PERIOD / . . . RSh . Up . N1 N2 N3 NEn",
    5: "LCt . LWi LAl . . Spc . . RAl . Fn Menu . . RCt Lt Dn Rt N0 . N.",
})
# The Flare has a narrower left Windows key, wired one column earlier.
ASUS_FLARE = {**{n: k for n, k in ASUS_FULL.items() if n != 29}, 13: "Left Win", 21: "Left Alt", 184: "Logo", 185: "Left underglow", 186: "Right underglow"}
ASUS_TKL = {n: k for n, k in ASUS_FULL.items() if n < 152 and n not in (128, 136, 144)}
ASUS_BAR = {6 + 8 * i: f"LightBar Led {i + 1}" for i in range(26)}
FALCHION = grid(8, {
    0: "Esc 1 2 3 4 5 6 7 8 9 0 - = Bks Insert",
    1: "Tab Q W E R T Y U I O P [ ] \\ Delete",
    2: "Caps A S D F G H J K L ; ' ISO2 Ent PgU",
    3: "LSh ISO1 Z X C V B N M , PERIOD / RSh Up PgD",
    4: "LCt LWi LAl . . . Spc . . . Fn RCt Lt Dn Rt",
})
FALCHION = {**FALCHION, 76: "Right Alt"}

# Corsair keyboards before 2020: a 12 x 12 grid read in reading order.
CORSAIR = grid(12, {
    0: "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11",
    1: "` 1 2 3 4 5 6 7 8 9 0 -",
    2: "Tab Q W E R T Y U I O P [",
    3: "Caps A S D F G H J K L ; '",
    4: "LSh ISO1 Z X C V B N M , PERIOD /",
    5: "LCt LWi LAl . Spc . . RAl RWi Menu . Bri",
    6: "F12 Prt Scr Pau Insert Home PgU ] \\ ISO2 Ent",
    7: "= . Bks Delete End PgD RSh RCt Up Lt Dn Rt",
    8: "Lock Mute Stop Prev Play Next NLk N/ N* N- N+ NEn",
    9: "N7 N8 N9 . N4 N5 N6 N1 N2 N3 N0 N.",
})
CORSAIR_LOGO = {47: "Logo Left", 59: "Logo Right", 125: "Profile"}
K95 = {**grid(12, {10: "G1 G2 G3 G4 G5 G6 G7 G8 G9 G10", 11: "MR M1 M2 M3 G11 G12 G13 G14 G15 G16 G17 G18"})}
K95_PLATINUM = {**{10 + 12 * i: f"G{i + 1}" for i in range(6)}, 59: "Logo", 125: "Profile"}
# The light bar of the K95 Platinum: 19 lights from left to right, wired out of order.
for _i, _n in enumerate([144, 145, 146, 158, 160, 147, 148, 149, 150, 151, 152, 153, 154, 155, 159, 162, 161, 156, 157]):
    K95_PLATINUM[_n] = f"Lightbar Led {_i + 1}"

# HyperX with the F2 frame: columns of 6.
HYPERX_6 = {
    0: "Esc . F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Prt Scr Pau",
    1: "` 1 2 3 4 5 6 7 8 9 0 - = Bks Insert Home PgU NLk N/ N* N-",
    2: "Tab Q W E R T Y U I O P [ ] \\ Delete End PgD N7 N8 N9 N+",
    3: "Caps A S D F G H J K L ; ' ISO2 Ent . . . N4 N5 N6",
}
ELITE_2 = grid(6, {**HYPERX_6,
    4: "LSh Z X C V B N M , PERIOD / . . RSh . Up . N1 N2 N3",
    5: "LCt LWi LAl . . Spc . . RAl Menu Fn . . RCt Lt Dn Rt N0 . N. NEn"})
ELITE_2.update({114: "Mute", 120: "Prev", 123: "Play", 124: "Next", **{126 + i: f"LightBar Led {i + 1}" for i in range(18)}})
ORIGINS = grid(6, {**HYPERX_6,
    4: "LSh Z X C V B N M , PERIOD / . . Up . N1 . N2 N3",
    5: "LWi LAl Spc . . RAl . . Fn . Menu . RSh RCt Lt Dn Rt N0 . N. LCt"})
ORIGINS.update({6: "ISO1", 118: "Num Enter"})
# HyperX 60 % and 65 %: one light after the other, row by row.
SMALL = {**row(1, "Esc 1 2 3 4 5 6 7 8 9 0 - = . Bks"), **row(16, "Tab Q W E R T Y U I O P [ ] \\"), **row(30, "Caps A S D F G H J K L ; ' . Ent"),
         **row(44, "LSh . Z X C V B N M , PERIOD / . RSh LCt LWi LAl LSpc Spc RSpc RAl")}
ORIGINS_60 = {**SMALL, 65: "Menu", 66: "Right Ctrl", 70: "Fn"}
ORIGINS_65 = {**SMALL, **row(68, "Fn Home Delete PgU PgD Up Lt Dn Rt")}
# HyperX Alloy FPS and Elite: blocks of 16, eight blocks across, read in reading order.
FPS = grid(16, {
    4: "Esc F1 F2 F3 F4 F5 F6 F7 F8", 12: "F9 F10 F11", 10: "F12 Prt Scr Pau Insert Home PgU ] \\",
    5: "` 1 2 3 4 5 6 7 8", 13: "9 0 -", 11: "= . Bks Delete End PgD RSh RCt Up",
    6: "Tab Q W E R T Y U I", 14: "O P [", 34: "Ent",
    7: "Caps A S D F G H J K", 15: "L ; '",
    8: "LSh . Z X C V B N M", 16: ", PERIOD /",
    9: "LCt LWi LAl . Spc . . RAl Fn", 17: "Menu", 19: "Lt Dn Rt",
    64: "NLk N/ N* N- N+ NEn", 61: "N7 N8 N9 . N4 N5", 65: "N6 N1 N2 N3 N0 N.",
})
ELITE = {**FPS, **{150 + i: f"LightBar Led {i + 1}" for i in range(18)}, **row(168, "Prev Play Next Mute")}

# EVGA: 21 lights a row, one after the other.
EVGA = {**row(1, "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Prt Scr Pau"), 18: "Rewind", 19: "Pause", 20: "Skip",
        **row(22, "` 1 2 3 4 5 6 7 8 9 0 - = Bks Insert Home PgU NLk N/ N* N-"),
        **row(44, "Tab Q W E R T Y U I O P [ ] \\ Delete End PgD N7 N8 N9 N+"),
        **row(66, "Caps A S D F G H J K L ; ' Ent N4 N5 N6"),
        **row(83, "LSh Z X C V B N M , PERIOD / RSh . Up . N1 N2 N3 NEn . LCt LWi LAl Spc RAl Fn Menu RCt Lt Dn Rt N0 N."),
        118: "Mute", 119: "ISO2", 120: "ISO1"}
EVGA_Z20 = {**EVGA, **{0: "Game", 21: "E1", 43: "E2", 65: "E3", 82: "E4", 102: "E5"}, **{160 + i: f"UnderGlow{i + 1}" for i in range(9)}, **{176 + i: f"UnderGlow{i + 10}" for i in range(9)}}

# SteelSeries Apex M750: 22 lights a row, from the bottom row up.
M750 = {**row(0, "LCt LWi LAl . Spc . . . . RAl Fn Menu RCt . . Lt Dn Rt . N0 . N."),
        **row(22, "LSh Z X C V B N M , PERIOD / . RSh . . . Up . N1 N2 N3 NEn"),
        **row(44, "Caps A S D F G H J K L ; ' . Ent . . . . N4 N5 N6 ."), **row(66, "Tab Q W E R T Y U I O P [ ] . \\ Delete End PgD N7 N8 N9 N+"),
        **row(88, "` 1 2 3 4 5 6 7 8 9 0 - = . Bks Insert Home PgU NLk N/ N* N-"), **row(110, "Esc F1 F2 F3 F4 . F5 F6 F7 F8 . F9 F10 F11 F12 Prt Scr Pau")}
M750.pop(33, None)

# USB HID usage families, with the lights that are not ordinary keys.
def corsair_usage(modifiers, first, extra):
    return {**usage(first, modifiers), **extra}


_G = {131 + i: f"G{i + 1}" for i in range(6)}
_MEDIA = {110: "Windows Lock", 98: "Media Mute", 119: "Media Stop", 122: "Media Previous", 120: "Media Play/Pause", 121: "Media Next", 124: "Profile"}
K55 = corsair_usage(105, 0, {122: "Fn", **_G})
K60 = corsair_usage(101, -4, {108: "Fn"})
K70_PRO = corsair_usage(101, -4, {118: "Fn", **_MEDIA, 109: "Brightness", 133: "Logo Left", 134: "Logo Right", 136: "LSpace", 137: "RSpace"})
K100 = corsair_usage(101, -4, {118: "Fn", **{127 + i: f"G{i + 1}" for i in range(6)}, **{186 + i: f"Logo {i + 1}" for i in range(3)}, 133: "Control Wheel Center",
                                185: "Control Wheel 1", **{176 + i: f"Control Wheel {i}" for i in range(2, 9)}, **_MEDIA, **{134 + i: f"LightBar Led {i + 1}" for i in range(22)},
                                **{156 + i: f"LeftBar {i + 1}" for i in range(11)}, **{167 + i: f"RightBar {i + 1}" for i in range(11)}})
G413 = {**usage(), 231: "Fn"}
G815 = {**usage(0, 107), 114: "Fn", **{183 + i: f"G{i + 1}" for i in range(5)}, 213: "G logo", 156: "Brightness", 161: "Previous", 158: "Play", 160: "Next", 159: "Media Mute"}

_CORSAIR_FN = {**CORSAIR, 101: "Fn"}
RULES = {
    "asus-rog-falchion": FALCHION,
    **dict.fromkeys(["asus-rog-strix-flare", "asus-rog-strix-flare-cod", "asus-rog-strix-flare-pnk-ltd"], ASUS_FLARE),
    "asus-rog-strix-scope": ASUS_FULL,
    "asus-rog-strix-scope-rx": {**ASUS_FULL, 168: "ROG 1", 176: "ROG 2"},
    "asus-rog-strix-scope-rx-tkl": ASUS_FULL,
    **dict.fromkeys(["asus-rog-strix-scope-tkl", "asus-rog-strix-scope-tkl-pnk-ltd", "asus-rog-strix-scope-nx-tkl-moonlight-white"], {**ASUS_TKL, 128: "Logo 1", 144: "Logo 2", **ASUS_BAR}),
    **dict.fromkeys(["corsair-k65-lux-rgb", "corsair-k65-rgb", "corsair-k65-rgb-rapidfire", "corsair-k68-red", "corsair-k68-red-shadow", "corsair-k70-rgb", "corsair-k70-rgb-rapidfire", "corsair-strafe-red"], CORSAIR),
    **dict.fromkeys(["corsair-k70-lux", "corsair-k70-rgb-mk-2", "corsair-k70-rgb-mk-2-low-profile", "corsair-k70-rgb-mk-2-se"], {**CORSAIR, **CORSAIR_LOGO}),
    "corsair-k68-rgb": {**_CORSAIR_FN, 125: "Profile", 142: "Volume Down", 130: "Volume Up"},
    "corsair-strafe": {**_CORSAIR_FN, 59: "Logo", 125: "Profile"},
    "corsair-strafe-mk-2": {**_CORSAIR_FN, **CORSAIR_LOGO},
    "corsair-k95-rgb": {**CORSAIR, **K95},
    **dict.fromkeys(["corsair-k95-rgb-platinum", "corsair-k95-rgb-platinum-se"], {**_CORSAIR_FN, **K95_PLATINUM}),
    **dict.fromkeys(["corsair-k55-rgb-pro-xt", "corsair-k57-rgb"], K55),
    **dict.fromkeys(["corsair-k60-rgb-pro", "corsair-k60-rgb-pro-low-profile", "corsair-k60-rgb-pro-se"], K60),
    **dict.fromkeys(["corsair-k70-rgb-pro", "corsair-k70-pro-opx-white"], K70_PRO),
    "corsair-k100-mx-red": K100,
    **dict.fromkeys(["hyperx-alloy-elite-2", "hyperx-alloy-elite-2-hp"], ELITE_2),
    "hyperx-alloy-origins": ORIGINS,
    **dict.fromkeys(["hyperx-alloy-origins-60", "hyperx-alloy-origins-60-hp"], ORIGINS_60),
    "hyperx-alloy-origins-65-hp": ORIGINS_65,
    "hyperx-alloy-fps-rgb": FPS,
    "hyperx-alloy-elite-rgb": ELITE,
    "evga-z15-keyboard": EVGA,
    "evga-z20-keyboard": EVGA_Z20,
    "steelseries-apex-m750": M750,
    **dict.fromkeys(["logitech-g413", "logitech-g513", "logitech-g910"], G413),
    "logitech-pro": {n: k for n, k in G413.items() if not k.startswith("Num")},
    **dict.fromkeys(["logitech-g813-rgb-mechanical-gaming-keyboard", "logitech-g815-rgb-mechanical-gaming-keyboard",
                     "logitech-g915-wireless-rgb-mechanical-gaming-keyboard", "logitech-g915tkl-wireless-rgb-mechanical-gaming-keyboard"], G815),
}


# Right-hand modifiers from left to right where they differ from Alt, Fn, Win, Menu, Ctrl.
ORDER = ["Right Alt", "Fn", "Right Win", "Menu", "Right Ctrl"]
# Buttons above the keys, from left to right.
TOP = ["Profile", "Brightness", "Windows Lock", "MR", "M1", "M2", "M3", "Logo", "Logo Left", "Logo Right", "Media Mute", "Media Stop", "Media Previous", "Media Play/Pause", "Media Next", "Volume Down", "Volume Up"]
# Models whose first macro key is level with the F row.
TOP_MACROS = ["corsair-k55-rgb-pro-xt", "corsair-k57-rgb"]
MENU_BEFORE_FN = ["hyperx-alloy-origins-60", "hyperx-alloy-origins-60-hp"]


def lights(device):
    """[[light, name, place in its line, line]] for the generator."""
    order = ["Right Alt", "Menu", "Right Ctrl", "Fn"] if device in MENU_BEFORE_FN else ORDER
    out = []
    for i, (n, k) in enumerate(RULES[device].items()):
        m = re.fullmatch(r"G(\d+)|E(\d)", k)
        line = int(m[1] or m[2]) if m else 0 if k == "Game" else {"Delete": 1, "Page Up": 2, "Page Down": 3}.get(k, 0)
        if device == "hyperx-alloy-origins-65-hp":
            line = {"Home": 0, "Delete": 1, "Page Up": 2, "Page Down": 3}.get(k, 0)
        if m and m[1] and device in TOP_MACROS:
            line -= 1
        side = 50 + TOP.index(k) if k in TOP else 99 if k == "Right underglow" or re.fullmatch(r"UnderGlow1[0-8]", k) else 0 if "nder" in k else i + 2
        out.append([n, k, order.index(k) if k in order else side, line])
    return out
