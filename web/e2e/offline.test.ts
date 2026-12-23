import { expect, type Page, test } from "@playwright/test"

import { waitForCopy } from "./offline"
import { enter } from "./people"

test("searches, opens and saves without a connection, also after a restart", async ({ page }) => {
  await enter(page)
  await addItem(page, "Claw hammer", await page.screenshot({ type: "jpeg" }))
  await waitForCopy(page, 1)
  await expect.poll(() => page.evaluate(countPhotoCopies)).toBe(1)

  await page.context().setOffline(true)
  await page.goto("/")
  await expect(page.getByText("No connection. You see everything as of")).toBeVisible()
  await page.getByRole("searchbox").fill("hamer")
  const result = page.getByRole("region", { name: "Closest matches" }).getByRole("listitem")
  await expect(result).toContainText("Claw hammer")
  await expect(result.locator("img")).not.toHaveJSProperty("naturalWidth", 0)
  await result.click()
  await page.getByRole("button", { name: "One more" }).click()
  await page.getByRole("button", { name: "Save" }).click()
  await page.getByRole("searchbox").fill("")
  await addItem(page, "Drill")

  // The app is closed and opened again before there is a connection.
  await page.goto("/")
  const items = page.getByRole("region", { name: "Newest notes and items" }).getByRole("listitem")
  await expect(items).toHaveCount(2)
  await expect(items.first()).toContainText("Drill")
  await expect(items.first()).toContainText("Not sent yet")
  await expect(items.last()).toContainText("Not sent yet")

  await page.context().setOffline(false)
  await expect(page.getByText("Not sent yet")).toHaveCount(0)
  await expect(page.getByText("No connection.")).toBeHidden()
  await page.reload()
  await expect(items).toHaveCount(2)
  await expect(items.last()).toContainText("2, place unknown")
})

test("sends what is waiting although the app is closed", async ({ page, context }) => {
  await enter(page)
  await waitForCopy(page)
  await context.setOffline(true)
  await addItem(page, "Drill")
  await expect(page.getByRole("listitem")).toContainText("Not sent yet")

  // Not a page of the app, so only its service worker can send.
  const other = await context.newPage()
  await page.close()
  await context.setOffline(false)
  await other.goto("/icon.svg")
  await announceConnection(other)
  await expect
    .poll(async () => {
      const answer = await context.request.get("/api/records")
      return ((await answer.json()) as unknown[]).length
    })
    .toBe(1)
})

/** Chromium does this by itself, but not in the private windows of tests. */
async function announceConnection(page: Page) {
  const devTools = await page.context().newCDPSession(page)
  const registered = new Promise<string>((resolve) =>
    devTools.on("ServiceWorker.workerRegistrationUpdated", ({ registrations }) => {
      if (registrations[0]) resolve(registrations[0].registrationId)
    }),
  )
  await devTools.send("ServiceWorker.enable")
  await devTools.send("ServiceWorker.dispatchSyncEvent", {
    origin: new URL(page.url()).origin,
    registrationId: await registered,
    tag: "send",
    lastChance: true,
  })
}

async function addItem(page: Page, name: string, photo?: Buffer) {
  await page.getByRole("link", { name: "New item" }).click()
  if (photo) {
    const file = { name: "photo.jpg", mimeType: "image/jpeg", buffer: photo }
    await page.getByLabel("Choose photos").setInputFiles(file)
    await expect(page.getByRole("link", { name: "Show the photo" })).toBeVisible()
  }
  await page.getByLabel("Name").fill(name)
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("searchbox")).toBeVisible()
}

const countPhotoCopies = async () => (await (await caches.open("photos")).keys()).length
