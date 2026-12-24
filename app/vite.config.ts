import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // The Community section imports the shared community kit (../community-kit).
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/.release/**"] }, fs: { allow: [".", "../community-kit"] } },
  build: { target: "es2022", outDir: "dist" },
});
