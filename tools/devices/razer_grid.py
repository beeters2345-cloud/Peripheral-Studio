"""Which frame position lights which key on Razer keyboards.

Razer publishes one key grid for its keyboards in the Chroma SDK (6 rows, 22 columns; the RZKEY
values are row and column). Every model checked so far uses that grid, whole or cut to its size,
some with the first column missing or one more in front. This file states the grid, the shift per
model and what is left over (logos, media keys, macro keys, side lights). Written for this project.

EUR_1 and EUR_2 are the two extra keys of European boards, JPN_1 to JPN_5 those of Japanese ones.
"""
GRID = {}


def row(r, first, names):
    for i, n in enumerate(names.split()):
        if n != "_":
            GRID[n] = (r, first + i)



row(0, 1, "ESCAPE _ F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 PRINT_SCREEN SCROLL_LOCK PAUSE_BREAK")
row(1, 1, "BACK_TICK 1 2 3 4 5 6 7 8 9 0 MINUS EQUALS BACKSPACE INSERT HOME PAGE_UP NUMPAD_LOCK NUMPAD_DIVIDE NUMPAD_TIMES NUMPAD_MINUS")
row(2, 1, "TAB Q W E R T Y U I O P LEFT_BRACKET RIGHT_BRACKET ANSI_BACK_SLASH DELETE END PAGE_DOWN NUMPAD_7 NUMPAD_8 NUMPAD_9 NUMPAD_PLUS")
row(3, 1, "CAPS_LOCK A S D F G H J K L SEMICOLON QUOTE _ ANSI_ENTER _ _ _ NUMPAD_4 NUMPAD_5 NUMPAD_6")
row(4, 1, "LEFT_SHIFT _ Z X C V B N M COMMA PERIOD FORWARD_SLASH _ RIGHT_SHIFT _ UP_ARROW _ NUMPAD_1 NUMPAD_2 NUMPAD_3 NUMPAD_ENTER")
row(5, 1, "LEFT_CONTROL LEFT_WINDOWS LEFT_ALT _ _ _ SPACE _ _ _ RIGHT_ALT RIGHT_FUNCTION MENU RIGHT_CONTROL LEFT_ARROW DOWN_ARROW RIGHT_ARROW _ NUMPAD_0 NUMPAD_PERIOD")

REGIONAL = {"EUR_1": (3, 13), "EUR_2": (4, 2), "JPN_1": (0, 21), "JPN_2": (4, 13), "JPN_3": (5, 4), "JPN_4": (5, 9), "JPN_5": (5, 10)}

# model: (rows left out at the top, columns to move, keys of the grid the model lacks, what differs or is added)
MODELS = {
    "Razer BlackWidow 2019": (0, 0, "SPACE", [[5, 6, "SPACE"], [5, 10, "RIGHT_ALT"], [5, 11, "Logo"]]),
    "Razer BlackWidow Chroma": (0, 0, "", [[0, 20, "Logo"], [1, 0, "Key: M1"], [2, 0, "Key: M2"], [3, 0, "Key: M3"], [4, 0, "Key: M4"], [5, 0, "Key: M5"]]),
    "Razer BlackWidow Chroma Tournament Edition": (0, 0, "NUMPAD_0 NUMPAD_1 NUMPAD_2 NUMPAD_3 NUMPAD_4 NUMPAD_5 NUMPAD_6 NUMPAD_7 NUMPAD_8 NUMPAD_9 NUMPAD_DIVIDE NUMPAD_ENTER NUMPAD_LOCK NUMPAD_MINUS NUMPAD_PERIOD NUMPAD_PLUS NUMPAD_TIMES", [[0, 20, "Logo"]]),
    "Razer BlackWidow Chroma V2": (0, 0, "", [[0, 20, "Logo"], [1, 0, "Key: M1"], [2, 0, "Key: M2"], [3, 0, "Key: M3"], [4, 0, "Key: M4"], [5, 0, "Key: M5"]]),
    "Razer BlackWidow Elite": (0, 0, "SPACE", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"], [5, 6, "SPACE"], [5, 10, "RIGHT_ALT"], [5, 11, "Logo"]]),
    "Razer Blackwidow V3": (0, 0, "SPACE", [[5, 11, "Logo"]]),
    "Razer BlackWidow V3 Pro (Wired)": (0, -1, "", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"], [3, 14, "Logo"]]),
    "Razer BlackWidow V3 Pro (Bluetooth)": (0, -1, "", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"], [3, 14, "Logo"]]),
    "Razer BlackWidow V3 Pro (Wireless)": (0, -1, "", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"], [3, 14, "Logo"]]),
    "Razer BlackWidow V3 TKL": (0, 0, "", []),
    "Razer BlackWidow V3 Mini (Wired)": (1, -1, "BACKSPACE DELETE DOWN_ARROW LEFT_ARROW", [[0, 0, "ESCAPE"], [0, 14, "BACKSPACE"], [0, 15, "DELETE"], [1, 15, "PAGE_UP"], [2, 15, "PAGE_DOWN"], [3, 14, "INSERT"], [4, 12, "RIGHT_CONTROL"], [4, 13, "LEFT_ARROW"]]),
    "Razer BlackWidow V3 Mini (Wireless)": (1, -1, "BACKSPACE DELETE DOWN_ARROW LEFT_ARROW", [[0, 0, "ESCAPE"], [0, 14, "BACKSPACE"], [0, 15, "DELETE"], [1, 15, "PAGE_UP"], [2, 15, "PAGE_DOWN"], [3, 14, "INSERT"], [4, 12, "RIGHT_CONTROL"], [4, 13, "LEFT_ARROW"]]),
    "Razer Blackwidow V4": (0, 1, "", [[0, 1, "Key: M6"], [0, 19, "MEDIA_PREVIOUS"], [0, 20, "MEDIA_PLAY_PAUSE"], [0, 21, "MEDIA_NEXT"], [0, 22, "MEDIA_MUTE"], [1, 1, "Key: M5"], [2, 1, "Key: M4"], [3, 1, "Key: M3"], [4, 1, "Key: M2"], [5, 1, "Key: M1"]]),
    "Razer Blackwidow V4 Pro": (0, 1, "", [[0, 1, "Key: Dial"], [0, 19, "MEDIA_PREVIOUS"], [0, 20, "MEDIA_PLAY_PAUSE"], [0, 21, "MEDIA_NEXT"], [0, 22, "MEDIA_MUTE"], [1, 1, "Key: M5"], [2, 1, "Key: M4"], [3, 1, "Key: M3"], [4, 1, "Key: M2"], [5, 1, "Key: M1"]]),
    "Razer Blackwidow V4 Pro 75% (Wired)": (0, 0, "BACKSPACE DELETE", [[0, 0, "Left Underglow 0"], [0, 2, "F1"], [0, 3, "F2"], [0, 4, "F3"], [0, 5, "F4"], [0, 6, "F5"], [0, 7, "F6"], [0, 8, "F7"], [0, 9, "F8"], [0, 10, "F9"], [0, 11, "F10"], [0, 12, "F11"], [0, 13, "F12"], [0, 14, "Left Underglow 1"], [0, 15, "Left Underglow 5"], [0, 16, "Left Underglow 8"], [0, 17, "Right Underglow 0"], [1, 0, "Left Underglow 2"], [1, 15, "BACKSPACE"], [1, 16, "DELETE"], [1, 17, "Right Underglow 2"], [2, 0, "Left Underglow 3"], [2, 16, "PAGE_UP"], [2, 17, "Right Underglow 3"], [3, 0, "Left Underglow 4"], [3, 16, "PAGE_DOWN"], [3, 17, "Right Underglow 4"], [4, 0, "Left Underglow 6"], [4, 15, "UP_ARROW"], [4, 16, "INSERT"], [4, 17, "Right Underglow 6"], [5, 0, "Left Underglow 7"], [5, 13, "RIGHT_CONTROL"], [5, 14, "LEFT_ARROW"], [5, 15, "DOWN_ARROW"], [5, 16, "RIGHT_ARROW"], [5, 17, "Right Underglow 7"]]),
    "Razer Blackwidow V4 Pro 75% (Wireless)": (0, 0, "BACKSPACE DELETE", [[0, 0, "Left Underglow 0"], [0, 2, "F1"], [0, 3, "F2"], [0, 4, "F3"], [0, 5, "F4"], [0, 6, "F5"], [0, 7, "F6"], [0, 8, "F7"], [0, 9, "F8"], [0, 10, "F9"], [0, 11, "F10"], [0, 12, "F11"], [0, 13, "F12"], [0, 14, "Left Underglow 1"], [0, 15, "Left Underglow 5"], [0, 16, "Left Underglow 8"], [0, 17, "Right Underglow 0"], [1, 0, "Left Underglow 2"], [1, 15, "BACKSPACE"], [1, 16, "DELETE"], [1, 17, "Right Underglow 2"], [2, 0, "Left Underglow 3"], [2, 16, "PAGE_UP"], [2, 17, "Right Underglow 3"], [3, 0, "Left Underglow 4"], [3, 16, "PAGE_DOWN"], [3, 17, "Right Underglow 4"], [4, 0, "Left Underglow 6"], [4, 15, "UP_ARROW"], [4, 16, "INSERT"], [4, 17, "Right Underglow 6"], [5, 0, "Left Underglow 7"], [5, 13, "RIGHT_CONTROL"], [5, 14, "LEFT_ARROW"], [5, 15, "DOWN_ARROW"], [5, 16, "RIGHT_ARROW"], [5, 17, "Right Underglow 7"]]),
    "Razer Blackwidow V4 75% (Wired)": (0, 0, "BACKSPACE DELETE", [[0, 0, "Left Underglow 0"], [0, 2, "F1"], [0, 3, "F2"], [0, 4, "F3"], [0, 5, "F4"], [0, 6, "F5"], [0, 7, "F6"], [0, 8, "F7"], [0, 9, "F8"], [0, 10, "F9"], [0, 11, "F10"], [0, 12, "F11"], [0, 13, "F12"], [0, 14, "Left Underglow 1"], [0, 15, "Left Underglow 5"], [0, 16, "Left Underglow 8"], [0, 17, "Right Underglow 0"], [1, 0, "Left Underglow 2"], [1, 15, "BACKSPACE"], [1, 16, "DELETE"], [1, 17, "Right Underglow 2"], [2, 0, "Left Underglow 3"], [2, 16, "PAGE_UP"], [2, 17, "Right Underglow 3"], [3, 0, "Left Underglow 4"], [3, 16, "PAGE_DOWN"], [3, 17, "Right Underglow 4"], [4, 0, "Left Underglow 6"], [4, 15, "UP_ARROW"], [4, 16, "INSERT"], [4, 17, "Right Underglow 6"], [5, 0, "Left Underglow 7"], [5, 13, "RIGHT_CONTROL"], [5, 14, "LEFT_ARROW"], [5, 15, "DOWN_ARROW"], [5, 16, "RIGHT_ARROW"], [5, 17, "Right Underglow 7"]]),
    "Razer Blackwidow V4 X": (0, 0, "", [[0, 0, "Key: M6"], [1, 0, "Key: M5"], [2, 0, "Key: M4"], [3, 0, "Key: M3"], [4, 0, "Key: M2"], [5, 0, "Key: M1"]]),
    "Razer Blackwidow V4 TKL (Wired)": (0, -1, "DELETE F9 INSERT NUMPAD_1 NUMPAD_4 RIGHT_ALT SPACE UP_ARROW", [[0, 11, "F9"], [0, 12, "F10"], [0, 13, "F11"], [0, 14, "F12"], [0, 15, "PRINT_SCREEN"], [0, 16, "SCROLL_LOCK"], [0, 17, "PAUSE_BREAK"], [1, 15, "INSERT"], [1, 16, "HOME"], [1, 17, "PAGE_UP"], [2, 15, "DELETE"], [2, 16, "END"], [2, 17, "PAGE_DOWN"], [4, 16, "UP_ARROW"], [5, 7, "SPACE"], [5, 11, "RIGHT_ALT"], [5, 12, "RIGHT_FUNCTION"], [5, 13, "MENU"], [5, 14, "RIGHT_CONTROL"], [5, 15, "LEFT_ARROW"], [5, 16, "DOWN_ARROW"], [5, 17, "RIGHT_ARROW"]]),
    "Razer Blackwidow V4 TKL (Wireless)": (0, -1, "DELETE F9 INSERT NUMPAD_1 NUMPAD_4 RIGHT_ALT SPACE UP_ARROW", [[0, 11, "F9"], [0, 12, "F10"], [0, 13, "F11"], [0, 14, "F12"], [0, 15, "PRINT_SCREEN"], [0, 16, "SCROLL_LOCK"], [0, 17, "PAUSE_BREAK"], [1, 15, "INSERT"], [1, 16, "HOME"], [1, 17, "PAGE_UP"], [2, 15, "DELETE"], [2, 16, "END"], [2, 17, "PAGE_DOWN"], [4, 16, "UP_ARROW"], [5, 7, "SPACE"], [5, 11, "RIGHT_ALT"], [5, 12, "RIGHT_FUNCTION"], [5, 13, "MENU"], [5, 14, "RIGHT_CONTROL"], [5, 15, "LEFT_ARROW"], [5, 16, "DOWN_ARROW"], [5, 17, "RIGHT_ARROW"]]),
    "Razer Blackwidow V4 Low Profile TKL (Wired)": (0, -1, "DELETE F9 INSERT NUMPAD_1 NUMPAD_4 RIGHT_ALT SPACE UP_ARROW", [[0, 11, "F9"], [0, 12, "F10"], [0, 13, "F11"], [0, 14, "F12"], [0, 15, "PRINT_SCREEN"], [0, 16, "SCROLL_LOCK"], [0, 17, "PAUSE_BREAK"], [1, 15, "INSERT"], [1, 16, "HOME"], [1, 17, "PAGE_UP"], [2, 15, "DELETE"], [2, 16, "END"], [2, 17, "PAGE_DOWN"], [4, 16, "UP_ARROW"], [5, 7, "SPACE"], [5, 11, "RIGHT_ALT"], [5, 12, "RIGHT_FUNCTION"], [5, 13, "MENU"], [5, 14, "RIGHT_CONTROL"], [5, 15, "LEFT_ARROW"], [5, 16, "DOWN_ARROW"], [5, 17, "RIGHT_ARROW"]]),
    "Razer Blackwidow V4 Low Profile TKL (Wireless)": (0, -1, "DELETE F9 INSERT NUMPAD_1 NUMPAD_4 RIGHT_ALT SPACE UP_ARROW", [[0, 11, "F9"], [0, 12, "F10"], [0, 13, "F11"], [0, 14, "F12"], [0, 15, "PRINT_SCREEN"], [0, 16, "SCROLL_LOCK"], [0, 17, "PAUSE_BREAK"], [1, 15, "INSERT"], [1, 16, "HOME"], [1, 17, "PAGE_UP"], [2, 15, "DELETE"], [2, 16, "END"], [2, 17, "PAGE_DOWN"], [4, 16, "UP_ARROW"], [5, 7, "SPACE"], [5, 11, "RIGHT_ALT"], [5, 12, "RIGHT_FUNCTION"], [5, 13, "MENU"], [5, 14, "RIGHT_CONTROL"], [5, 15, "LEFT_ARROW"], [5, 16, "DOWN_ARROW"], [5, 17, "RIGHT_ARROW"]]),
    "Razer BlackWidow X Chroma": (0, 0, "", [[0, 20, "Logo"]]),
    "Razer BlackWidow X Chroma Tournament Edition": (0, 0, "NUMPAD_0 NUMPAD_1 NUMPAD_2 NUMPAD_3 NUMPAD_4 NUMPAD_5 NUMPAD_6 NUMPAD_7 NUMPAD_8 NUMPAD_9 NUMPAD_DIVIDE NUMPAD_ENTER NUMPAD_LOCK NUMPAD_MINUS NUMPAD_PERIOD NUMPAD_PLUS NUMPAD_TIMES", [[0, 20, "Logo"]]),
    "Razer Cynosa Chroma": (0, 0, "", [[0, 20, "Logo"]]),
    "Razer Cynosa v2": (0, 0, "", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"], [4, 15, "MEDIA_VOLUME_UP"], [4, 17, "MEDIA_VOLUME_DOWN"]]),
    "Razer Ornata Chroma": (0, 0, "", []),
    "Razer Ornata Chroma V2": (0, 0, "", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"]]),
    "Razer Deathstalker V2": (0, -1, "BACKSPACE", [[1, 14, "BACKSPACE"], [1, 15, "INSERT"], [1, 16, "HOME"], [1, 17, "PAGE_UP"], [1, 18, "NUMPAD_LOCK"], [1, 19, "NUMPAD_DIVIDE"], [1, 20, "NUMPAD_TIMES"], [1, 21, "NUMPAD_MINUS"]]),
    "Razer DeathStalker V2 Pro TKL (Wired)": (0, -1, "PAUSE_BREAK PRINT_SCREEN SCROLL_LOCK", []),
    "Razer DeathStalker V2 Pro TKL (Wireless)": (0, -1, "PAUSE_BREAK PRINT_SCREEN SCROLL_LOCK", []),
    "Razer DeathStalker V2 Pro (Wireless)": (0, -1, "", []),
    "Razer DeathStalker V2 Pro (Wired)": (0, -1, "", []),
    "Razer Huntsman": (0, 0, "", []),
    "Razer Huntsman Elite": (0, 0, "", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"]]),
    "Razer Huntsman V2 Analog": (0, 0, "", [[0, 18, "MEDIA_PREVIOUS"], [0, 19, "MEDIA_PLAY_PAUSE"], [0, 20, "MEDIA_NEXT"], [0, 21, "MEDIA_MUTE"]]),
    "Razer Huntsman Mini": (1, 0, "", [[0, 1, "ESCAPE"]]),
    "Razer Huntsman Mini Analog": (1, 0, "", [[0, 1, "ESCAPE"]]),
    "Razer Huntsman Tournament Edition": (0, 0, "", []),
    "Razer Huntsman V2 TKL": (0, -1, "", []),
    "Razer Huntsman V2": (0, -1, "", [[0, 17, "MEDIA_PREVIOUS"], [0, 18, "MEDIA_PLAY_PAUSE"], [0, 19, "MEDIA_NEXT"], [0, 20, "MEDIA_MUTE"]]),
    "Razer Huntsman V3 Pro": (0, 0, "NUMPAD_PERIOD RIGHT_ARROW", [[0, 18, "Media group"], [0, 20, "Media: Volume Dial"], [5, 18, "NUMPAD_0"], [5, 19, "NUMPAD_PERIOD"]]),
    "Razer Huntsman V3 Pro TKL White": (0, 0, "NUMPAD_1 NUMPAD_4 NUMPAD_7 NUMPAD_LOCK PAUSE_BREAK", [[0, 15, "Xbox Game Bar"], [0, 16, "MEDIA_PLAY_PAUSE"], [0, 18, "Media: Volume Dial"]]),
    "Razer Tartarus V2": (9, 0, "", [[0, 0, "Key: 01"], [0, 1, "Key: 02"], [0, 2, "Key: 03"], [0, 3, "Key: 04"], [0, 4, "Key: 05"], [1, 0, "Key: 06"], [1, 1, "Key: 07"], [1, 2, "Key: 08"], [1, 3, "Key: 09"], [1, 4, "Key: 10"], [2, 0, "Key: 11"], [2, 1, "Key: 12"], [2, 2, "Key: 13"], [2, 3, "Key: 14"], [2, 4, "Key: 15"], [3, 0, "Key: 16"], [3, 1, "Key: 17"], [3, 2, "Key: 18"], [3, 3, "Key: 19"], [3, 4, "Key: Scroll Wheel"], [3, 5, "Key: 20"]]),
}


def keymap(model, rows, cols):
    """[[row, column, name]] of every lit key; names as the generators use them."""
    if model not in MODELS:
        return []
    up, left, lacks, extra = MODELS[model]
    cells = {(r - up, c + left): n for n, (r, c) in GRID.items() if r >= up and 0 <= c + left < cols and r - up < rows and n not in lacks.split()}
    cells.update({(r, c): n for r, c, n in extra})
    plain = lambda n: n if " " in n or n in ("Logo",) else "KEY_EN_" + n
    return [[r, c, plain(n)] for (r, c), n in sorted(cells.items())]


# Names used in the definitions.
NAMES = {"EUR_2": "iso1", "EUR_1": "iso2", "JPN_1": "yen", "JPN_2": "ro", "JPN_3": "muhenkan", "JPN_4": "henkan", "JPN_5": "kana"}


def regional(model, rows, cols):
    """Frame positions of the regional keys that fit this model: {name: (row, column)}."""
    if model not in MODELS or MODELS[model][0] > 1:
        return {}
    up, left, _, extra = MODELS[model]
    taken = {(r, c) for r, c, _ in keymap(model, rows, cols)}
    out = {n: (r - up, c + left) for n, (r, c) in REGIONAL.items() if r >= up and 0 <= c + left < cols}
    return {n: p for n, p in out.items() if p not in taken}
