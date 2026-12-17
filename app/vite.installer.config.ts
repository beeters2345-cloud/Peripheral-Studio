import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// The installer's interface: the app's own styles and components, built on their own.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1421, strictPort: true, open: "/installer.html", watch: { ignored: ["**/src-tauri/**", "**/installer/src/**"] } },
  build: {
    target: "es2022",
    outDir: "dist-installer",
    emptyOutDir: true,
    rollupOptions: { input: "installer.html" },
  },
});
