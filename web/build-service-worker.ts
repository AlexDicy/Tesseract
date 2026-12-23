import { createHash } from "node:crypto"

import { build, type Plugin } from "vite"

const ENTRY = `${import.meta.dirname}/src/service-worker/index.ts`

/** Builds the service worker as one file, which changes whenever the page does. */
export function serviceWorker(): Plugin {
  return {
    name: "service-worker",
    apply: "build",
    async writeBundle({ dir }, bundle) {
      const files = Object.values(bundle)
      const version = createHash("sha256")
      for (const file of files) version.update(file.type === "asset" ? file.source : file.code)
      const assets = files
        .map((file) => `/${file.fileName}`)
        .filter((name) => name !== "/index.html")
      await build({
        configFile: false,
        publicDir: false,
        logLevel: "warn",
        resolve: { alias: { "@": `${import.meta.dirname}/src` } },
        define: {
          PAGE_VERSION: JSON.stringify(version.digest("hex").slice(0, 16)),
          PAGE_ASSETS: JSON.stringify(assets),
        },
        build: {
          outDir: dir,
          emptyOutDir: false,
          lib: {
            entry: ENTRY,
            formats: ["iife"],
            name: "worker",
            fileName: () => "service-worker.js",
          },
        },
      })
    },
  }
}
