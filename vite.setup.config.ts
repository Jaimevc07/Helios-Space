import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Frontend of the branded installer (setup/). Built into dist-setup/ and embedded by setup/src-tauri.
export default defineConfig({
  root: "setup",
  base: "./",
  publicDir: false,
  plugins: [react()],
  clearScreen: false,
  build: { outDir: "../dist-setup", emptyOutDir: true },
  server: { port: 1441, strictPort: true },
});