// Original line icons (24px grid, 1.5px stroke).
import type { SVGProps } from "react";

type P = SVGProps<SVGSVGElement> & { size?: number };
const base = (size = 18): SVGProps<SVGSVGElement> => ({
  width: size, height: size, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor",
  strokeWidth: 1.5, strokeLinecap: "square", strokeLinejoin: "miter",
});

export const Logo = ({ size = 18, ...p }: P) => (
  <svg width={size} height={size} viewBox="0 0 24 24" {...p}>
    <path fill="currentColor" d="M4 4h16v3h-3V7H7v10h10v-2h3v5H4zM17 9h3v4h-3zM10 10h4v4h-4z" />
  </svg>
);
export const Gear = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><circle cx="12" cy="12" r="3" /><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1" /></svg>
);
export const KeyboardIcon = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><rect x="2.5" y="6.5" width="19" height="11" /><path d="M6 10h1M9 10h1M12 10h1M15 10h1M18 10h0.5M6 13h1M18 13h0.5M9 14h6" /></svg>
);
export const MouseIcon = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><path d="M7 9a5 5 0 0 1 10 0v6a5 5 0 0 1-10 0z" /><path d="M12 4v5" /></svg>
);
export const MousepadIcon = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><rect x="3" y="6" width="18" height="12" rx="2" /><path d="M17 6v2" /></svg>
);
export const ChevronLeft = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M15 5l-7 7 7 7" /></svg>;
export const ChevronRight = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M9 5l7 7-7 7" /></svg>;
export const ChevronDown = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M6 9l6 6 6-6" /></svg>;
export const Caret = ({ size = 12, ...p }: P) => (
  <svg width={size} height={size} viewBox="0 0 12 12" {...p}><path fill="currentColor" d="M2 4h8L6 9z" /></svg>
);
export const Refresh = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M19 12a7 7 0 1 1-2.05-4.95M19 4v4h-4" /></svg>;
export const Minimize = () => <svg width="10" height="10" viewBox="0 0 10 10"><path stroke="currentColor" d="M0 5.5h10" /></svg>;
export const Maximize = () => <svg width="10" height="10" viewBox="0 0 10 10"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" /></svg>;
export const Close = ({ size = 10 }: { size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 10 10"><path stroke="currentColor" d="M0.5 0.5l9 9M9.5 0.5l-9 9" /></svg>
);
export const Help = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><circle cx="12" cy="12" r="9" /><path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .8-1 1.5V14M12 17v.5" /></svg>
);
export const Profiles = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><path d="M12 3l9 4.5-9 4.5-9-4.5zM3 12l9 4.5 9-4.5M3 16.5l9 4.5 9-4.5" /></svg>
);
export const More = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><circle cx="5" cy="12" r="1" fill="currentColor" /><circle cx="12" cy="12" r="1" fill="currentColor" /><circle cx="19" cy="12" r="1" fill="currentColor" /></svg>
);
export const Cable = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M9 3v4M15 3v4M7 7h10v4a5 5 0 0 1-10 0zM12 16v5" /></svg>;
export const Wireless = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}><path d="M4 9a11 11 0 0 1 16 0M7 12.5a7 7 0 0 1 10 0M10 16a3 3 0 0 1 4 0" /><circle cx="12" cy="19" r="0.8" fill="currentColor" /></svg>
);
export const Bluetooth = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M7 7.5l10 9L12 21V3l5 4.5-10 9" /></svg>;
export const Lock = ({ size, ...p }: P) => <svg {...base(size)} {...p}><rect x="5" y="11" width="14" height="10" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>;

// ---- Chroma Studio: tools and layer actions ----
export const Eye = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M2.5 12s3.5-6 9.5-6 9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6z" /><circle cx="12" cy="12" r="2.5" /></svg>;
export const EyeOff = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M4 4l16 16M9.9 6.3A9.7 9.7 0 0 1 12 6c6 0 9.5 6 9.5 6a16 16 0 0 1-2.6 3.3M6.3 7.9C3.9 9.6 2.5 12 2.5 12s3.5 6 9.5 6a9 9 0 0 0 3.6-.7" /></svg>;
export const Folder = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M3 6.5h6l2 2h10v10H3z" /></svg>;
export const FolderPlus = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M3 6.5h6l2 2h10v10H3zM12 11.5v5M9.5 14h5" /></svg>;
export const Duplicate = ({ size, ...p }: P) => <svg {...base(size)} {...p}><rect x="8" y="8" width="12" height="12" /><path d="M16 8V4H4v12h4" /></svg>;
export const Trash = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6" /></svg>;
export const Undo = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3" /></svg>;
export const Redo = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M15 14l5-5-5-5M20 9H10a6 6 0 0 0 0 12h3" /></svg>;
export const Cursor = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M5 3l14 8-6 1.5L10 19z" /></svg>;
export const Brush = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M20 4L10 14M9 13c-3 0-4 2-4 4s-1 3-2 3h6c2 0 3-1.5 3-3.5z" /></svg>;
export const Bucket = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M5 11l7-7 7 7-7 7zM5 11h14M20 15s1.5 2 1.5 3a1.5 1.5 0 0 1-3 0c0-1 1.5-3 1.5-3z" /></svg>;
export const Eraser = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M14 4l6 6-9 9H6l-3-3zM9 9l6 6M11 19h9" /></svg>;
export const Hand = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M7 12V6.5a1.5 1.5 0 0 1 3 0V11M10 10V4.5a1.5 1.5 0 0 1 3 0V10M13 10V5.5a1.5 1.5 0 0 1 3 0V11M16 11V8.5a1.5 1.5 0 0 1 3 0V15a6 6 0 0 1-6 6h-1a6 6 0 0 1-5-2.7L4 14a1.5 1.5 0 0 1 2.5-1.6L7 13" /></svg>;
export const Play = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M7 4.5v15L19 12z" fill="currentColor" /></svg>;
export const Pause = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M7 5h3v14H7zM14 5h3v14h-3z" fill="currentColor" /></svg>;
export const Plus = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M12 5v14M5 12h14" /></svg>;
export const Minus = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M5 12h14" /></svg>;
export const Target = ({ size, ...p }: P) => <svg {...base(size)} {...p}><circle cx="12" cy="12" r="7" /><path d="M12 2v4M12 18v4M2 12h4M18 12h4" /></svg>;
export const Reset = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M5 12a7 7 0 1 0 2.05-4.95M5 4v4h4" /></svg>;
export const Grip = ({ size, ...p }: P) => (
  <svg {...base(size)} {...p}>{[8, 12, 16].flatMap((y) => [9, 15].map((x) => <circle key={`${x}-${y}`} cx={x} cy={y} r="0.9" fill="currentColor" stroke="none" />))}</svg>
);

/** One icon per Studio effect (ADD EFFECT grid and layer rows). */
// Community section.
export const Community = ({ size, ...p }: P) => <svg {...base(size)} {...p}><rect x="3.5" y="3.5" width="7" height="7" /><rect x="13.5" y="3.5" width="7" height="7" /><rect x="3.5" y="13.5" width="7" height="7" /><path d="M17 13.5v7M13.5 17h7" /></svg>;
export const Search = ({ size, ...p }: P) => <svg {...base(size)} {...p}><circle cx="10.5" cy="10.5" r="6" /><path d="M15 15l5 5" /></svg>;
export const Download = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M12 4v11M7.5 10.5L12 15l4.5-4.5M5 19.5h14" /></svg>;
export const External = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M14 4h6v6M20 4l-9 9M18 14v6H4V6h6" /></svg>;
export const CopyIcon = ({ size, ...p }: P) => <svg {...base(size)} {...p}><rect x="8.5" y="8.5" width="11" height="11" /><path d="M15.5 8.5v-4h-11v11h4" /></svg>;
export const Shield = ({ size, ...p }: P) => <svg {...base(size)} {...p}><path d="M12 3l7.5 3v5.5c0 4.5-3.2 8-7.5 9.5-4.3-1.5-7.5-5-7.5-9.5V6z" /></svg>;

export const EffectIcon = ({ type, size = 22 }: { type: string; size?: number }) => {
  const b = base(size);
  switch (type) {
    case "breathing": return <svg {...b}><circle cx="12" cy="12" r="9" /><path d="M5 13c2-6 4-6 7 0s5 6 7 0" /></svg>;
    case "fire": return <svg {...b}><path d="M12 3c1 4 6 6 6 11a6 6 0 0 1-12 0c0-3 2-4 2-6 1.5 1 2 2.5 2 4 1-2 2-5 2-9z" /></svg>;
    case "reactive": return <svg {...b}><rect x="8" y="10" width="8" height="8" /><path d="M12 3v3M5 5l2 2M19 5l-2 2M3 12h2M19 12h2" /></svg>;
    case "ripple": return <svg {...b}><circle cx="12" cy="12" r="2" /><circle cx="12" cy="12" r="5.5" /><circle cx="12" cy="12" r="9" /></svg>;
    case "spectrum": return <svg {...b}><circle cx="12" cy="12" r="9" /><path d="M12 3v18M3 12h18M5.6 5.6l12.8 12.8M18.4 5.6L5.6 18.4" opacity="0.6" /></svg>;
    case "starlight": return <svg {...b}><path d="M8 4l1 3 3 1-3 1-1 3-1-3-3-1 3-1zM16 11l1.2 3 3 1-3 1.2L16 20l-1-3.8-3-1.2 3-1z" /></svg>;
    case "static": return <svg {...b}><circle cx="12" cy="12" r="9" /><circle cx="12" cy="12" r="5" fill="currentColor" /></svg>;
    case "wave": return <svg {...b}><circle cx="12" cy="12" r="9" /><path d="M5 10c2-2 3-2 5 0s3 2 5 0 3-2 4 0M5 15c2-2 3-2 5 0s3 2 5 0 3-2 4 0" /></svg>;
    case "wheel": return <svg {...b}><circle cx="12" cy="12" r="9" /><path d="M12 12l0-9M12 12l7.8 4.5M12 12l-7.8 4.5" /></svg>;
    case "gradient": return <svg {...b}><rect x="3.5" y="3.5" width="17" height="17" /><path d="M8 3.5v17M12.5 3.5v17M17 3.5v17" opacity="0.5" /></svg>;
    case "rain": return <svg {...b}><path d="M7 4v5M12 8v5M17 3v5M7 14v5M17 12v5M12 17v3" /></svg>;
    case "snake": return <svg {...b}><path d="M4 7h12v5H8v5h12" /></svg>;
    case "paint": return <svg {...b}><path d="M20 4L10 14M9 13c-3 0-4 2-4 4s-1 3-2 3h6c2 0 3-1.5 3-3.5z" /></svg>;
    // A screen casting light onto a strip of keys below it.
    case "ambient": return <svg {...b}><rect x="3.5" y="3.5" width="17" height="11" /><path d="M10 14.5l-3 3.5M14 14.5l3 3.5M4 20.5h16" /><path d="M7 7h4M7 10h7" opacity="0.6" /></svg>;
    case "keyframes": return <svg {...b}><path d="M3 18l5-9 5 5 4-9 4 6" /><circle cx="8" cy="9" r="1.6" fill="currentColor" /><circle cx="13" cy="14" r="1.6" fill="currentColor" /><circle cx="17" cy="5" r="1.6" fill="currentColor" /></svg>;
    case "audio": return <svg {...b}><path d="M4 10v4M8 7v10M12 4v16M16 8v8M20 11v2" /></svg>;
    // Community effect: a script.
    case "script": return <svg {...b}><rect x="3.5" y="4.5" width="17" height="15" /><path d="M9 9.5L6.5 12 9 14.5M15 9.5l2.5 2.5-2.5 2.5M13 8.5l-2 7" /></svg>;
    default: return <svg {...b}><circle cx="12" cy="12" r="9" /></svg>;
  }
};
