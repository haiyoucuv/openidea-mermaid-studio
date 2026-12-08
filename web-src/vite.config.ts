import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

function stripCrossOriginForOpenidea() {
  return {
    name: "strip-crossorigin-openidea",
    closeBundle() {
      const htmlPath = resolve(__dirname, "../web/index.html");
      if (existsSync(htmlPath)) {
        const html = readFileSync(htmlPath, "utf-8").replace(/ crossorigin/g, "");
        writeFileSync(htmlPath, html, "utf-8");
      }
    },
  };
}

export default defineConfig({
  base: "./",
  resolve: {
    alias: {
      "@": resolve(__dirname, "src"),
    },
  },
  css: {
    preprocessorOptions: {
      less: {
        javascriptEnabled: true,
      },
    },
  },
  build: {
    outDir: "../web",
    emptyOutDir: true,
    target: "es2022",
    chunkSizeWarningLimit: 3000,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules/mermaid") || id.includes("node_modules/cytoscape") || id.includes("node_modules/d3") || id.includes("node_modules/dagre") || id.includes("node_modules/elkjs")) {
            return "vendor-mermaid";
          }
          if (id.includes("node_modules/react")) return "vendor-react";
        },
      },
    },
  },
  plugins: [react(), stripCrossOriginForOpenidea()],
});
