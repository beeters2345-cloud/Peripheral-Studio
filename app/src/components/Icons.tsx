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
export const Lock = ({ size, ...p }: P) => <svg {...base(size)} {...p}><rect x="5" y="11" width="14" height="10" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>;
