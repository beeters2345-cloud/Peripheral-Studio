"""Scripted UI actions with timestamped markers, for correlating USB captures with app actions.

Coordinates are in the computer-use screenshot frame (SHOT_W wide); they are scaled to physical
pixels here. Every action is logged to the marks file *before* it happens, so captured USB traffic
can be attributed to the action that caused it.

Usage:
  python tools/ui_act.py MARKS.jsonl click X Y "label" [wait_s]
  python tools/ui_act.py MARKS.jsonl seq actions.json      # [{"op":"click","x":..,"y":..,"label":..,"wait":2}, ...]
  ops: click, dclick, drag (x,y,x2,y2), type (text), key (vk name), mark (label only), sleep
"""
import ctypes
import json
import sys
import time

SHOT_W = 1389
user32 = ctypes.windll.user32
user32.SetProcessDPIAware()
SCALE = user32.GetSystemMetrics(0) / SHOT_W

MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP = 0x0002, 0x0004
VK = {"enter": 0x0D, "esc": 0x1B, "tab": 0x09, "backspace": 0x08, "delete": 0x2E, "ctrl": 0x11, "a": 0x41}


def phys(x, y):
    return int(round(x * SCALE)), int(round(y * SCALE))


def move(x, y):
    user32.SetCursorPos(*phys(x, y))


def click(x, y, double=False):
    move(x, y)
    time.sleep(0.05)
    for _ in range(2 if double else 1):
        user32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0)
        time.sleep(0.03)
        user32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)
        time.sleep(0.06)


def drag(x, y, x2, y2):
    move(x, y)
    time.sleep(0.05)
    user32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0)
    steps = 15
    for i in range(1, steps + 1):
        move(x + (x2 - x) * i / steps, y + (y2 - y) * i / steps)
        time.sleep(0.02)
    user32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)


def key(name):
    vk = VK[name]
    user32.keybd_event(vk, 0, 0, 0)
    time.sleep(0.03)
    user32.keybd_event(vk, 0, 2, 0)


def type_text(text):
    for ch in text:  # unicode injection via WM_CHAR-equivalent SendInput is overkill here; ASCII only
        vk = user32.VkKeyScanW(ord(ch))
        shift = (vk >> 8) & 1
        if shift:
            user32.keybd_event(0x10, 0, 0, 0)
        user32.keybd_event(vk & 0xFF, 0, 0, 0)
        user32.keybd_event(vk & 0xFF, 0, 2, 0)
        if shift:
            user32.keybd_event(0x10, 0, 2, 0)
        time.sleep(0.02)


def run(marks, a):
    with open(marks, "a", encoding="utf-8") as f:
        f.write(json.dumps({"t": time.time(), **a}) + "\n")
    op = a["op"]
    if op == "click":
        click(a["x"], a["y"])
    elif op == "dclick":
        click(a["x"], a["y"], double=True)
    elif op == "drag":
        drag(a["x"], a["y"], a["x2"], a["y2"])
    elif op == "type":
        type_text(a["text"])
    elif op == "key":
        key(a["key"])
    time.sleep(a.get("wait", 2.0))


def main():
    marks, op = sys.argv[1], sys.argv[2]
    if op == "seq":
        with open(sys.argv[3], encoding="utf-8-sig") as f:
            seq = json.load(f)
        for a in seq:
            run(marks, a)
    elif op in ("click", "dclick"):
        run(marks, {"op": op, "x": float(sys.argv[3]), "y": float(sys.argv[4]), "label": sys.argv[5],
                    "wait": float(sys.argv[6]) if len(sys.argv) > 6 else 2.0})
    else:
        run(marks, {"op": op, "label": sys.argv[3], "wait": 0})


if __name__ == "__main__":
    main()
