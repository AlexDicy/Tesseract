import { defineConfig, devices } from "@playwright/test"

/** Needs a running Tesseract. See README.md. */
export default defineConfig({
  testDir: "e2e",
  // The first save on a new server waits until the model is downloaded.
  timeout: 120_000,
  expect: { timeout: 60_000 },
  use: { ...devices["Pixel 7"], baseURL: "http://localhost:8080", trace: "retain-on-failure" },
})
