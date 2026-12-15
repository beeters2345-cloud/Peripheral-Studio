// Development only: layout regression probe for the Chroma Studio "interface jumps up and cannot
// be restored" bug. Run `await layoutProbe()` in the demo (`vite dev`, `?demo`) on any page; it
// exercises the page the way the bug was triggered and reports every violated invariant.
//
// Invariants:
// 1. Containers that are not meant to scroll (.app, .content.full, .cs-view, .subnav vertically)
//    never end up scrolled, whatever gets focus or is scrolled into view.
// 2. Fixed chrome (tab strip, nav bar, sub-navigation, studio toolbar) stays inside the window.
// 3. Every focusable control in the page can be brought into view by its own scroll container
//    (nothing is cut off with no way to reach it).
// 4. Menus and pop-ups are drawn inside the window.

export interface ProbeResult { ok: boolean; checked: number; problems: string[] }

const FIXED = [".tabstrip", ".navbar", ".subnav", ".cs-toolbar", ".desk-configs"];
const NO_SCROLL = [".app", ".content.full", ".cs-view", ".desk-view"];

const describe = (el: Element) => {
  const h = el as HTMLElement;
  const label = h.getAttribute("aria-label") || h.textContent?.trim().slice(0, 30) || "";
  return `${el.tagName.toLowerCase()}${h.className && typeof h.className === "string" ? "." + h.className.split(" ").filter(Boolean).join(".") : ""}${label ? ` “${label}”` : ""}`;
};

// A timer, not requestAnimationFrame: hidden windows get no animation frames. Layout is read
// synchronously, which forces it to be up to date.
const frame = () => new Promise((r) => setTimeout(r, 0));

function scrolled(problems: string[], when: string) {
  for (const sel of NO_SCROLL) {
    document.querySelectorAll<HTMLElement>(sel).forEach((el) => {
      // A container that is meant to scroll (the stacked studio on narrow windows) may.
      if (/(auto|scroll)/.test(getComputedStyle(el).overflowY)) return;
      if (el.scrollTop !== 0 || el.scrollLeft !== 0) problems.push(`${when}: ${sel} scrolled to ${el.scrollLeft},${el.scrollTop}`);
    });
  }
  document.querySelectorAll<HTMLElement>(".subnav").forEach((el) => {
    if (el.scrollTop !== 0) problems.push(`${when}: .subnav scrolled vertically to ${el.scrollTop}`);
  });
  if (document.scrollingElement && document.scrollingElement.scrollTop !== 0) problems.push(`${when}: the document scrolled to ${document.scrollingElement.scrollTop}`);
}

function chromeVisible(problems: string[], when: string) {
  for (const sel of FIXED) {
    document.querySelectorAll<HTMLElement>(sel).forEach((el) => {
      const r = el.getBoundingClientRect();
      // Chrome inside a scrolling page (narrow layouts) scrolls with it on purpose.
      if (r.height === 0 || scroller(el)) return;
      if (r.top < -0.5 || r.bottom > innerHeight + 0.5) problems.push(`${when}: ${sel} is outside the window (top ${Math.round(r.top)}, bottom ${Math.round(r.bottom)})`);
    });
  }
}

/** The nearest ancestor that can actually scroll. */
function scroller(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    const s = getComputedStyle(p);
    if (/(auto|scroll)/.test(s.overflowY) && p.scrollHeight > p.clientHeight + 1) return p;
  }
  return null;
}

export async function layoutProbe(root: ParentNode = document): Promise<ProbeResult> {
  const problems: string[] = [];
  scrolled(problems, "at start");
  chromeVisible(problems, "at start");
  const focusables = [...root.querySelectorAll<HTMLElement>("main button, main input, main select, main [tabindex]:not([tabindex='-1'])")]
    .filter((el) => !(el as HTMLButtonElement).disabled && el.getClientRects().length > 0);
  for (const el of focusables) {
    el.focus();
    el.scrollIntoView({ block: "nearest" });
    await frame();
    const before = problems.length;
    scrolled(problems, `after focusing ${describe(el)}`);
    chromeVisible(problems, `after focusing ${describe(el)}`);
    // Reachable: the control is in the window or its scroll container can bring it there.
    const r = el.getBoundingClientRect();
    const main = document.querySelector("main")!.getBoundingClientRect();
    const inView = r.bottom > main.top && r.top < Math.min(innerHeight, main.bottom) + 0.5;
    if (!inView && !scroller(el)) problems.push(`${describe(el)} is outside the visible area and nothing can scroll to it`);
    if (problems.length > before + 6) break; // one broken state is enough to report
  }
  (document.activeElement as HTMLElement | null)?.blur();
  // The sub-navigation scrolls sideways on narrow windows but must never scroll vertically
  // (the mouse wheel over the profile bar moved it out of view): its overflow must not allow it
  // and its content must fit its height.
  document.querySelectorAll<HTMLElement>(".subnav").forEach((el) => {
    const oy = getComputedStyle(el).overflowY;
    if (oy === "auto" || oy === "scroll") problems.push(`.subnav can scroll vertically (overflow-y: ${oy})`);
    if (el.scrollHeight > el.clientHeight + 1) problems.push(`.subnav content is ${el.scrollHeight - el.clientHeight}px taller than the bar`);
  });
  // The document itself never scrolls: everything lives in the app's own panes.
  const doc = document.scrollingElement as HTMLElement | null;
  if (doc && doc.scrollHeight > doc.clientHeight + 1) problems.push(`the page is ${doc.scrollHeight - doc.clientHeight}px taller than the window`);
  // Pop-ups inside the window.
  document.querySelectorAll<HTMLElement>(".popover").forEach((p) => {
    const r = p.getBoundingClientRect();
    if (r.left < -0.5 || r.top < -0.5 || r.right > innerWidth + 0.5 || r.bottom > innerHeight + 0.5) problems.push(`${describe(p)} extends outside the window`);
  });
  return { ok: problems.length === 0, checked: focusables.length, problems: [...new Set(problems)] };
}
