// Menus and pop-up panels, rendered at the top of the document (a portal) with fixed positioning.
//
// Why: a menu drawn inside its anchor's container is clipped by any ancestor that scrolls or
// clips, and it adds to that ancestor's scrollable overflow. In the device sub-navigation (which
// scrolls sideways on narrow windows, so its overflow is not visible) that made the profile menus
// invisible and let the mouse wheel scroll the whole bar out of view. A portal has no clipping
// ancestor. The panel is placed below its anchor, or above it when there is more room there,
// is kept inside the window, and scrolls within itself when the window is too short.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";

type Anchor = RefObject<HTMLElement | null> | { x: number; y: number };

const MARGIN = 8;

function rectOf(a: Anchor): DOMRect | null {
  if ("current" in a) return a.current?.getBoundingClientRect() ?? null;
  return new DOMRect(a.x, a.y, 0, 0);
}

export function Popover({ anchor, onClose, children, width, className = "menu", role, align = "start", label }: {
  anchor: Anchor;
  onClose: () => void;
  children: ReactNode;
  width?: number;
  className?: string;
  role?: string;
  align?: "start" | "end";
  label?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [style, setStyle] = useState<CSSProperties>({ position: "fixed", left: -9999, top: -9999, visibility: "hidden" });
  const [above, setAbove] = useState(false);

  const place = useCallback(() => {
    const r = rectOf(anchor);
    const el = ref.current;
    if (!r || !el) return;
    const vw = window.innerWidth, vh = window.innerHeight;
    const w = Math.min(width ?? el.offsetWidth, vw - 2 * MARGIN);
    const natural = el.scrollHeight;
    const below = vh - r.bottom - MARGIN - 4;
    const over = r.top - MARGIN - 4;
    const up = natural > below && over > below;
    const maxH = Math.max(80, up ? over : below);
    let left = align === "end" ? r.right - w : r.left;
    left = Math.max(MARGIN, Math.min(left, vw - w - MARGIN));
    const top = up ? Math.max(MARGIN, r.top - 4 - Math.min(natural, maxH)) : r.bottom + 4;
    setAbove(up);
    const next: CSSProperties = { position: "fixed", left: Math.round(left), top: Math.round(top), width: width ? w : undefined, maxHeight: Math.round(maxH), overflowY: "auto" };
    // Only a real change re-renders (placing runs after every render of the content).
    setStyle((s) => (JSON.stringify(s) === JSON.stringify(next) ? s : next));
  }, [anchor, width, align]);

  useLayoutEffect(() => { place(); });

  useEffect(() => {
    const close = (e: PointerEvent) => {
      const t = e.target as Node;
      if (ref.current?.contains(t)) return;
      if ("current" in anchor && anchor.current?.contains(t)) return;
      onClose();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    const re = () => place();
    window.addEventListener("pointerdown", close, true);
    window.addEventListener("keydown", key);
    window.addEventListener("resize", re);
    // Anchors inside scrolling panels move: follow them (capture: scroll does not bubble).
    window.addEventListener("scroll", re, true);
    return () => {
      window.removeEventListener("pointerdown", close, true);
      window.removeEventListener("keydown", key);
      window.removeEventListener("resize", re);
      window.removeEventListener("scroll", re, true);
    };
  }, [anchor, onClose, place]);

  return createPortal(
    <div ref={ref} className={`${className} popover${above ? " above" : ""}`} role={role} aria-label={label} style={style}>
      {children}
    </div>,
    document.body,
  );
}

/** Open state for a popover anchored to a button. */
export function usePopover<T extends HTMLElement = HTMLButtonElement>() {
  const [open, setOpen] = useState(false);
  const ref = useRef<T>(null);
  const close = useCallback(() => setOpen(false), []);
  return { open, setOpen, ref, close };
}
