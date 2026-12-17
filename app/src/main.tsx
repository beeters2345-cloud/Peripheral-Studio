import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import { ReferenceView } from "./lighting/ReferenceView";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/motion.css";

// Desktop app, not a web page: no browser context menu outside text fields.
window.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest("input, textarea, dd")) e.preventDefault();
});

async function start() {
  // Development only: a simulated keyboard for reviewing the interface in a browser.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) (await import("./dev/demo")).installDemo();
  // The calibration wizard's full-screen reference colour runs in its own window.
  let label = "main";
  try { label = getCurrentWindow().label; } catch { /* plain browser: no Tauri window */ }
  // Development only: every device drawing on one page, for visual checks.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("gallery")) {
    const { Gallery } = await import("./dev/Gallery");
    createRoot(document.getElementById("root")!).render(<Gallery />);
    return;
  }
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      {label === "reference" ? <ReferenceView /> : <App />}
    </StrictMode>,
  );
}
start();
