import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// Root Vite ada di `ui/` sesuai struktur proyek PRD 6.3, sedangkan `package.json`
// dan `src-tauri/` berada di root workspace agar CLI Tauri mudah dipakai.
export default defineConfig({
  root: "ui",
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
  },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    // WebView2 di Windows 10/11 sudah modern; target ini menjaga bundle kecil.
    target: "chrome105",
    sourcemap: false,
  },
  test: {
    environment: "jsdom",
    setupFiles: ["src/setupTests.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    css: false,
    restoreMocks: true,
  },
});
