// Animated building blocks. Timings and the on/off setting live in motion.ts and motion.css.
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { EASE_OUT, moves, play } from "../motion";

/** The highlight behind the chosen item of a tab bar or switch, which slides to the next choice.
 *  Put the ref on the container (class `slides`) and mark the chosen child with `.active` or `.on`.
 *  The movement is a CSS transition, so quick clicks redirect it from wherever it is. */
export function useIndicator<T extends HTMLElement>(active: string) {
  const ref = useRef<T>(null);
  useLayoutEffect(() => {
    const box = ref.current;
    if (!box) return;
    const place = () => {
      const on = box.querySelector<HTMLElement>(":scope > .active, :scope > .on");
      box.style.setProperty("--ix", `${on?.offsetLeft ?? 0}px`);
      box.style.setProperty("--iy", `${on?.offsetTop ?? 0}px`);
      box.style.setProperty("--iw", `${on?.offsetWidth ?? 0}px`);
      box.style.setProperty("--ih", `${on?.offsetHeight ?? 0}px`);
      box.toggleAttribute("data-none", !on);
    };
    place();
    // The first position is not a movement; neither is one caused by resizing.
    const id = requestAnimationFrame(() => box.setAttribute("data-ready", ""));
    let first = true;
    const ro = new ResizeObserver(() => {
      if (first) { first = false; return; }
      box.removeAttribute("data-ready");
      place();
      requestAnimationFrame(() => box.setAttribute("data-ready", ""));
    });
    ro.observe(box);
    for (const c of box.children) ro.observe(c);
    return () => { cancelAnimationFrame(id); ro.disconnect(); };
  }, [active]);
  return ref;
}

/** Content that opens and closes. It is removed once closed; reopening halfway turns it around. */
export function Collapse({ open, children, className }: { open: boolean; children: ReactNode; className?: string }) {
  const [present, setPresent] = useState(open);
  const ref = useRef<HTMLDivElement>(null);
  const was = useRef(open);
  const height = useRef<number | null>(null);
  if (open && !present) setPresent(true);
  // The height on screen right now, read before this render changes it.
  if (was.current !== open) height.current = ref.current?.getBoundingClientRect().height ?? 0;
  useLayoutEffect(() => {
    if (was.current === open) return;
    was.current = open;
    const el = ref.current;
    if (!el) return;
    const from = height.current ?? 0;
    if (!moves()) { if (!open) setPresent(false); return; }
    const to = open ? el.scrollHeight : 0;
    el.style.overflow = "clip";
    const a = play(el, "collapse", [{ height: `${from}px`, opacity: from ? 1 : 0 }, { height: `${to}px`, opacity: open ? 1 : 0 }], "panel", EASE_OUT);
    if (!a) { el.style.overflow = ""; if (!open) setPresent(false); return; }
    a.addEventListener("finish", () => { el.style.overflow = ""; if (!was.current) setPresent(false); });
  }, [open, present]);
  if (!present) return null;
  return <div ref={ref} className={className} inert={!open}>{children}</div>;
}

/** Rows slide to their new places when `order` changes. Rows carry `data-row`. */
export function useReorder<T extends HTMLElement>(order: string) {
  const ref = useRef<T>(null);
  const before = useRef(new Map<string, number>());
  useLayoutEffect(() => {
    const now = new Map<string, number>();
    ref.current?.querySelectorAll<HTMLElement>("[data-row]").forEach((el) => {
      const id = el.dataset.row!, top = el.offsetTop, old = before.current.get(id);
      now.set(id, top);
      if (!moves() || !before.current.size) return;
      if (old == null) play(el, "row", [{ opacity: 0, transform: "translateX(-6px)" }, { opacity: 1, transform: "none" }], "reorder");
      else if (old !== top) play(el, "row", [{ transform: `translateY(${old - top}px)` }, { transform: "none" }], "reorder");
    });
    before.current = now;
  }, [order]);
  return ref;
}
