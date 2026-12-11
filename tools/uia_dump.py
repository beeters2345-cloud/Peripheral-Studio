"""Dump the UI Automation tree of a top-level window as indented text (read-only).

Usage: .venv\\Scripts\\python -I tools\\uia_dump.py "<window name>" [max_depth] [out.txt]
Only reads names, control types, values and states; never invokes controls.
"""
import sys

import uiautomation as auto

SKIP_EMPTY = {"PaneControl", "GroupControl", "CustomControl"}


def walk(ctrl, depth, max_depth, out):
    if depth > max_depth:
        return
    for child in ctrl.GetChildren():
        name = (child.Name or "").strip().replace("\n", " ")
        ctype = child.ControlTypeName
        extra = []
        try:
            if child.GetPattern(auto.PatternId.ValuePattern):
                v = child.GetValuePattern().Value
                if v:
                    extra.append(f"value={v!r}")
            if child.GetPattern(auto.PatternId.RangeValuePattern):
                rv = child.GetRangeValuePattern()
                extra.append(f"range={rv.Value}[{rv.Minimum}..{rv.Maximum}]")
            if child.GetPattern(auto.PatternId.TogglePattern):
                extra.append(f"toggle={child.GetTogglePattern().ToggleState}")
            if child.GetPattern(auto.PatternId.SelectionItemPattern) and child.GetSelectionItemPattern().IsSelected:
                extra.append("selected")
        except Exception:
            pass
        if name or extra or ctype not in SKIP_EMPTY:
            out.append("  " * depth + f"[{ctype.replace('Control', '')}] {name} {' '.join(extra)}".rstrip())
        walk(child, depth + 1, max_depth, out)


def main():
    title = sys.argv[1]
    max_depth = int(sys.argv[2]) if len(sys.argv) > 2 else 40
    win = auto.WindowControl(searchDepth=1, Name=title)
    if not win.Exists(3):
        sys.exit(f"window {title!r} not found")
    out = []
    walk(win, 0, max_depth, out)
    text = "\n".join(out)
    if len(sys.argv) > 3:
        with open(sys.argv[3], "w", encoding="utf-8") as f:
            f.write(text)
        print(f"wrote {len(out)} lines to {sys.argv[3]}")
    else:
        print(text)


if __name__ == "__main__":
    main()
