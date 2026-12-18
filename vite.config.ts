import { fileURLToPath, URL } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// tauri.conf.json 的 devUrl/build.frontendDist 与此处保持一致
export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // cargo 构建产物在 target/ 下，Windows 上监听这些 exe 会 EBUSY
      ignored: ["**/target/**", "**/dist/**"],
    },
  },
  build: {
    target: "chrome105",
    outDir: "dist",
  },
});
