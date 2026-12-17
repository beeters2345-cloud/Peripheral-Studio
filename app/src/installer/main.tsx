import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Installer } from "./Installer";
import "../styles/tokens.css";
import "../styles/app.css";
import "../styles/motion.css";
import "./installer.css";

// A desktop installer, not a web page: no browser context menu outside text.
window.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement).closest(".inst-log, .inst-path")) e.preventDefault();
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Installer />
  </StrictMode>,
);
