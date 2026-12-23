import tailwindcss from "@tailwindcss/vite"
import vue from "@vitejs/plugin-vue"
import { defineConfig } from "vitest/config"

import { serviceWorker } from "./build-service-worker.ts"

export default defineConfig({
  plugins: [vue(), tailwindcss(), serviceWorker()],
  resolve: { alias: { "@": `${import.meta.dirname}/src` } },
  server: {
    // For the filler words, which the server uses too.
    fs: { allow: [".."] },
    proxy: Object.fromEntries(
      ["/api", "/mcp", "/.well-known"].map((path) => [path, "http://127.0.0.1:8080"]),
    ),
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
    setupFiles: ["src/testing/setup.ts"],
  },
})
