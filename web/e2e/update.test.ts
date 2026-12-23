import { createServer } from "node:http"
import type { AddressInfo } from "node:net"

import { test } from "@playwright/test"

test("changes to a new version of the page between two pages", async ({ page, baseURL }) => {
  let isUpdated = false
  // Playwright can't change what a service worker loads, so this stands between it and the server.
  const proxy = createServer(async ({ url }, response) => {
    const answer = await fetch(baseURL + url!)
    let body = Buffer.from(await answer.arrayBuffer())
    if (isUpdated && url === "/service-worker.js") {
      const newWorker = body.toString().replace(/page-\w{16}/, "page-new")
      body = Buffer.from(newWorker.replaceAll(/\/assets\/[\w-]+\.js/g, "/icon.svg"))
    }
    response.setHeader("Content-Type", answer.headers.get("Content-Type")!).end(body)
  }).listen()
  await page.goto(`http://localhost:${(proxy.address() as AddressInfo).port}/share`)
  await page.evaluate(() => navigator.serviceWorker.ready)

  isUpdated = true
  await page.evaluate(async () => {
    const changed = new Promise((resolve) =>
      navigator.serviceWorker.addEventListener("controllerchange", resolve),
    )
    document.dispatchEvent(new Event("visibilitychange"))
    await changed
  })
  const reloaded = page.waitForEvent("load")
  await page.getByRole("button", { name: "Back" }).click()
  await reloaded
  proxy.close()
})
