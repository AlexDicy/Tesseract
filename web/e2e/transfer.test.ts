import { expect, test } from "@playwright/test"

import { enter } from "./people"

test("moves an item to someone else with a file, although the connection breaks", async ({
  page,
  browser,
}) => {
  await enter(page)
  await page.getByRole("link", { name: "New item" }).click()
  const buffer = await page.screenshot({ type: "jpeg" })
  const photo = { name: "hammer.jpg", mimeType: "image/jpeg", buffer }
  await page.getByLabel("Choose photos").setInputFiles(photo)
  await page.getByLabel("Name").fill("Claw hammer")
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("listitem")).toContainText("Claw hammer")

  await page.getByRole("link", { name: "Settings" }).click()
  await page.getByRole("link", { name: "Open export and import" }).click()
  await page.getByRole("button", { name: "Prepare the file" }).click()
  const download = page.waitForEvent("download")
  await page.getByRole("link", { name: "Download" }).click()
  const file = await (await download).path()

  const other = await browser.newPage()
  await enter(other)
  let isBroken = true
  await other.route("**/content?offset=*", (route) => {
    const answer = isBroken ? route.abort() : route.continue()
    isBroken = false
    return answer
  })
  await other.goto("/export-and-import")
  await other.getByLabel("Choose a file").setInputFiles(file)
  await expect(other.getByText("1 note or item, 1 photo")).toBeVisible()
  await other.getByRole("button", { name: "Import" }).click()
  await expect(other.getByText("Imported 1 note or item.")).toBeVisible()
  await other.goto("/")
  const item = other.getByRole("listitem")
  await expect(item).toContainText("Claw hammer")
  await expect(item.locator("img")).not.toHaveJSProperty("naturalWidth", 0)
  await other.close()
})
