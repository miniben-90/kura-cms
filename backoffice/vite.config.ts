import { defineConfig } from "vitest/config";
import solid from "@solidjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import fs from "node:fs";
import path from "node:path";

// Real path of the project (Windows: the drive letter in its true case). A terminal may report `f:\…` while
// modules resolve to `F:\…`: the same file then gets two module ids and is bundled twice, and Solid contexts
// (the router's) stop matching between the copies. Root and aliases use the real path.
const here = fs.realpathSync.native(import.meta.dirname);

// The application is served by the Rust server under /admin; built files go to /admin/app-assets
// (the /admin/assets folder is reserved to the server-rendered login page).
export default defineConfig({
  root: here,
  base: "/admin/",
  // SOLID_DEV=1 yarn build: development runtime of Solid in the build (readable diagnostics, e.g. for the E2E).
  plugins: [tailwindcss(), solid(process.env.SOLID_DEV === "1" ? { dev: true } : {})],
  resolve: {
    alias: { "@": path.resolve(here, "src") },
  },
  build: {
    assetsDir: "app-assets",
    target: "es2022",
    sourcemap: false,
    // Libraries in a chunk of their own: they only change with a dependency upgrade, so a release of the application
    // keeps them in the browser cache. The sections (src/sections/) are split by their dynamic imports (src/index.tsx).
    rolldownOptions: { output: { codeSplitting: { groups: [{ name: "vendor", test: /node_modules/ }] } } },
  },
  server: {
    port: 5173,
    // In development: first log in on http://localhost:8080/admin/login (the session cookie is shared
    // between ports), then open http://localhost:5173/admin/.
    proxy: {
      "/api": "http://127.0.0.1:8080",
      "/media": "http://127.0.0.1:8080",
      "/admin/login": "http://127.0.0.1:8080",
      "/admin/logout": "http://127.0.0.1:8080",
      "/admin/assets": "http://127.0.0.1:8080",
      "/themes": "http://127.0.0.1:8080",
      "/site-icon": "http://127.0.0.1:8080",
      "/favicon.ico": "http://127.0.0.1:8080",
      "/site-logo": "http://127.0.0.1:8080",
    },
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test/setup.ts"],
    css: false,
    // solid-js, @solidjs/* and their direct consumers are inlined by the Solid plugin; libraries built on them too.
    server: { deps: { inline: [/solid-js/, /@solidjs/, /@kobalte/, /@tanstack/, /@corvu/] } },
  },
});
