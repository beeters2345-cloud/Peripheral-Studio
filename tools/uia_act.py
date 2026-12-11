"""UI Automation actions on a named window, with timestamped markers (for capture correlation).

Usage:
  python tools/uia_act.py MARKS.jsonl "<window name>" seq actions.json
  ops: {"op":"select","name":"PERFORMANCE"}           TabItem/ListItem/RadioButton by exact name
       {"op":"invoke","name":"...","type":"Button"}   click a control by exact name (type optional)
       {"op":"toggle","name":"..."}                   TogglePattern
       {"op":"range","index":0,"value":800}           set the N-th Slider (document order)
       {"op":"edit","index":0,"value":"800"}          set the N-th Edit via ValuePattern
       {"op":"dump","file":"out.txt"}                 interactive controls with names/values/states
  every op takes "label" and "wait" (seconds, default 2)
"""
import json
import sys
import time

import uiautomation as auto

INTERACTIVE = {"ButtonControl", "TabItemControl", "RadioButtonControl", "CheckBoxControl", "SliderControl",
               "EditControl", "ComboBoxControl", "ListItemControl", "MenuItemControl", "HyperlinkControl"}


def walk(ctrl, depth=0, max_depth=60):
    if depth > max_depth:
        return
    for c in ctrl.GetChildren():
        yield c
        yield from walk(c, depth + 1, max_depth)


def find_all(win, ctype=None, name=None):
    for c in walk(win):
        if ctype and c.ControlTypeName != ctype:
            continue
        if name is not None and (c.Name or "").strip() != name:
            continue
        yield c


def state(c):
    s = []
    try:
        if c.GetPattern(auto.PatternId.SelectionItemPattern) and c.GetSelectionItemPattern().IsSelected:
            s.append("selected")
    except Exception:
        pass
    try:
        if c.GetPattern(auto.PatternId.TogglePattern):
            s.append(f"toggle={c.GetTogglePattern().ToggleState}")
    except Exception:
        pass
    try:
        if c.GetPattern(auto.PatternId.RangeValuePattern):
            r = c.GetRangeValuePattern()
            s.append(f"range={r.Value}[{r.Minimum}..{r.Maximum}]")
        elif c.GetPattern(auto.PatternId.ValuePattern):
            v = c.GetValuePattern().Value
            if v:
                s.append(f"value={v!r}")
    except Exception:
        pass
    return " ".join(s)


def do(win, a):
    op = a["op"]
    if op == "select":
        c = next(c for c in walk(win) if (c.Name or "").strip() == a["name"]
                 and c.ControlTypeName in ("TabItemControl", "ListItemControl", "RadioButtonControl"))
        try:
            c.GetSelectionItemPattern().Select()
        except Exception:
            c.Click(simulateMove=False)
    elif op == "invoke":
        c = next(find_all(win, (a.get("type") + "Control") if a.get("type") else None, a["name"]))
        try:
            c.GetInvokePattern().Invoke()
        except Exception:
            c.Click(simulateMove=False)
    elif op == "toggle":
        next(find_all(win, None, a["name"])).GetTogglePattern().Toggle()
    elif op == "range":
        sl = list(find_all(win, "SliderControl"))[a["index"]]
        sl.GetRangeValuePattern().SetValue(float(a["value"]))
    elif op == "edit":
        ed = list(find_all(win, "EditControl"))[a["index"]]
        ed.GetValuePattern().SetValue(str(a["value"]))
        ed.SendKeys("{Enter}")
    elif op == "dump":
        with open(a["file"], "w", encoding="utf-8") as f:
            for c in walk(win):
                if c.ControlTypeName in INTERACTIVE or c.ControlTypeName == "TextControl":
                    f.write(f"[{c.ControlTypeName[:-7]}] {(c.Name or '').strip()[:120]} {state(c)}\n")


def main():
    marks, wname, _, path = sys.argv[1:5]
    win = auto.WindowControl(searchDepth=1, Name=wname)
    if not win.Exists(5):
        raise SystemExit(f"window {wname!r} not found")
    try:
        if win.GetWindowPattern().WindowVisualState == auto.WindowVisualState.Minimized:
            win.GetWindowPattern().SetWindowVisualState(auto.WindowVisualState.Normal)
    except Exception:
        pass
    with open(path, encoding="utf-8-sig") as f:
        seq = json.load(f)
    for a in seq:
        if a["op"] != "dump":
            with open(marks, "a", encoding="utf-8") as m:
                m.write(json.dumps({"t": time.time(), **a}) + "\n")
        do(win, a)
        time.sleep(a.get("wait", 2.0 if a["op"] != "dump" else 0))


if __name__ == "__main__":
    main()
