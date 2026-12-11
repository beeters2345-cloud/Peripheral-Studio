"""Interactive firmware effect-id probe for the AULA F75 (wired), with automatic restore.

Writes only the 128-byte lighting block (wired command 0x04), the write Lumen75 verified on
258A:010C. Each write is the owner's *original* block from the latest backup with a single byte
changed: offset 10, the hardware effect id. Every write is read back with 0x84 and must match.
On exit (button, window close, Ctrl+C or an exception) the original block is written back and
verified byte for byte.

Usage:
  .venv\\Scripts\\python tools\\f75_effect_probe.py            open the probe window
  .venv\\Scripts\\python tools\\f75_effect_probe.py --selftest re-write the current block unchanged, verify, exit
  .venv\\Scripts\\python tools\\f75_effect_probe.py --restore  write the backup's block back and verify
"""
import datetime
import glob
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import f75_backup as fb  # noqa: E402  (shares the allow-listed read path and collection finder)
import hid  # noqa: E402
import psutil  # noqa: E402

WRITE_LED = 0x04
EFFECT_OFFSET = 10
MIN_WRITE_GAP = 0.5  # seconds between persistent writes (no streaming here)
IDS = list(range(0, 35))  # aula-f75-hub reports trying 1-34 on hardware; 0 is "off" in both tables
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RESULTS = os.path.join(REPO, "research", "hid", "f75_effect_ids.json")


def latest_backup():
    dirs = sorted(glob.glob(os.path.join(os.environ["APPDATA"], "PeripheralStudio", "backups", "f75-*")))
    if not dirs:
        raise SystemExit("No backup found. Run tools/f75_backup.py first.")
    with open(os.path.join(dirs[-1], "led_block.bin"), "rb") as f:
        block = f.read()
    if len(block) != 128 or block[-2:] != b"\x5A\xA5":
        raise SystemExit("Backup LED block is malformed.")
    return dirs[-1], block


class F75:
    def __init__(self):
        if any((p.info["name"] or "").lower() == "oemdrv.exe" for p in psutil.process_iter(["name"])):
            raise SystemExit("Quit the official AULA app (OemDrv.exe) first.")
        self.dev = hid.device()
        self.dev.open_path(fb.find_config_collection())
        ident, _ = fb.request(self.dev, 0x82, sub=1)
        if ident != fb.EXPECTED_ID:
            self.dev.close()
            raise SystemExit("Not the tri-mode F75. No writes.")
        self.last_write = 0.0

    def read_led(self):
        led, _ = fb.request(self.dev, 0x84)
        if led[-2:] != b"\x5A\xA5":
            raise IOError("LED block read without signature")
        return led

    def write_led(self, block):
        """The only write this tool can send: 0x04 with a full, signed 128-byte block."""
        if len(block) != 128 or block[-2:] != b"\x5A\xA5":
            raise ValueError("refusing to write a malformed LED block")
        wait = MIN_WRITE_GAP - (time.monotonic() - self.last_write)
        if wait > 0:
            time.sleep(wait)
        pkt = bytearray(fb.REPORT_LEN)
        pkt[0:8] = bytes([fb.REPORT_ID, WRITE_LED, 0x00, 0x00, 0x01, 0x00, 0x80, 0x00])
        pkt[8:8 + 128] = block
        self.dev.send_feature_report(bytes(pkt))
        self.last_write = time.monotonic()
        time.sleep(0.05)
        for _ in range(3):
            back = self.read_led()
            if back == block:
                return True
            time.sleep(0.1)
        return False

    def close(self):
        self.dev.close()


def restore(kb, original):
    ok = kb.write_led(original)
    final = kb.read_led()
    return ok and final == original


def load_results():
    if os.path.exists(RESULTS):
        with open(RESULTS, encoding="utf-8") as f:
            return json.load(f)
    return {"device": "258A:010C tri-mode F75, firmware V11.0.0", "notes": {}}


def save_results(res):
    os.makedirs(os.path.dirname(RESULTS), exist_ok=True)
    with open(RESULTS, "w", encoding="utf-8") as f:
        json.dump(res, f, indent=2, ensure_ascii=False)


def run_gui(kb, original):
    import tkinter as tk
    from tkinter import ttk

    res = load_results()
    state = {"i": IDS.index(original[EFFECT_OFFSET]) if original[EFFECT_OFFSET] in IDS else 0, "restored": False}

    root = tk.Tk()
    root.title("F75 effect-id probe (writes lighting block 0x04, restores on close)")
    root.configure(bg="#111")
    root.attributes("-topmost", True)
    style = ttk.Style(root)
    style.theme_use("clam")
    for w in ("TLabel", "TButton", "TFrame"):
        style.configure(w, background="#111", foreground="#eee")
    style.configure("TButton", background="#222", padding=6)
    style.map("TButton", background=[("active", "#333")])

    big = ttk.Label(root, font=("Segoe UI", 28, "bold"))
    big.pack(pady=(14, 2))
    status = ttk.Label(root, font=("Segoe UI", 10))
    status.pack()
    current_note = ttk.Label(root, font=("Segoe UI", 10, "italic"), foreground="#aaa")
    current_note.pack(pady=(2, 8))

    def apply():
        eid = IDS[state["i"]]
        block = bytearray(original)
        block[EFFECT_OFFSET] = eid
        big.config(text=f"Effect id {eid}")
        status.config(text="writing…")
        root.update_idletasks()
        try:
            ok = kb.write_led(bytes(block))
            status.config(text="applied ✓ read-back matches" if ok else "⚠ read-back did NOT match (keyboard may not accept this id)")
            res["notes"].setdefault(str(eid), {})["readback_ok"] = ok
        except Exception as e:  # keep the window alive so restore still runs
            status.config(text=f"error: {e}")
        n = res["notes"].get(str(eid), {}).get("seen")
        current_note.config(text=f"noted: {n}" if n else "not noted yet")
        save_results(res)

    def step(d):
        state["i"] = max(0, min(len(IDS) - 1, state["i"] + d))
        apply()

    def note(text):
        eid = IDS[state["i"]]
        text = text.strip()
        if not text:
            return
        res["notes"].setdefault(str(eid), {})["seen"] = text
        save_results(res)
        current_note.config(text=f"noted: {text}")
        entry.delete(0, "end")
        step(1)

    nav = ttk.Frame(root)
    nav.pack(pady=4)
    ttk.Button(nav, text="◀ Previous id", command=lambda: step(-1)).pack(side="left", padx=4)
    ttk.Button(nav, text="Next id ▶", command=lambda: step(1)).pack(side="left", padx=4)

    ttk.Label(root, text="What does the keyboard show? (click one, or type and press Enter — this also moves to the next id)").pack(pady=(10, 4))
    quick = ttk.Frame(root)
    quick.pack()
    labels = ["All off", "Static", "Breathing", "Rainbow / spectrum", "Wave", "Ripple from keypress",
              "Reacts to keypress", "Raindrops / random dots", "Twinkle / stars", "Snake", "Stream / flowing",
              "Rotating / wheel", "Waterfall", "Same as previous", "Nothing changed"]
    for n, lbl in enumerate(labels):
        ttk.Button(quick, text=lbl, command=lambda l=lbl: note(l)).grid(row=n // 5, column=n % 5, padx=3, pady=3, sticky="ew")
    entry = ttk.Entry(root, width=70)
    entry.pack(pady=8)
    entry.bind("<Return>", lambda e: note(entry.get()))
    ttk.Label(root, text="Tip: for reactive effects, type a few keys into the box to trigger them.", foreground="#888").pack()

    def finish():
        if state["restored"]:
            return
        status.config(text="restoring your original lighting…")
        root.update_idletasks()
        ok = restore(kb, original)
        state["restored"] = True
        res["restored_ok"] = ok
        res["finished"] = datetime.datetime.now().isoformat(timespec="seconds")
        save_results(res)
        print("RESTORED OK" if ok else "RESTORE FAILED: run with --restore")
        root.destroy()

    ttk.Button(root, text="Restore my original lighting and close", command=finish).pack(pady=12)
    root.protocol("WM_DELETE_WINDOW", finish)
    apply()
    try:
        root.mainloop()
    finally:
        if not state["restored"]:
            ok = restore(kb, original)
            print("RESTORED OK (fallback)" if ok else "RESTORE FAILED: run with --restore")


def main():
    bdir, original = latest_backup()
    kb = F75()
    try:
        current = kb.read_led()
        if "--restore" in sys.argv:
            print("restore:", "OK, matches backup" if restore(kb, original) else "FAILED")
            return
        if current != original:
            raise SystemExit(f"The keyboard's lighting block differs from the backup in {bdir}. "
                             "Take a fresh backup before probing.")
        if "--selftest" in sys.argv:
            ok = kb.write_led(current)
            print("selftest write of unchanged block:", "read-back matches" if ok else "MISMATCH")
            print("final state equals backup:", kb.read_led() == original)
            return
        run_gui(kb, original)
    finally:
        kb.close()


if __name__ == "__main__":
    main()
