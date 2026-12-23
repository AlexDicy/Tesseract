import { expect, type Page, test } from "@playwright/test"

import { accept, enter, newName, run } from "./people"

let userName: string

test.beforeEach(async ({ page }) => {
  userName = await enter(page)
})

test("saves a note, finds it by its meaning, changes, deletes and restores it", async ({
  page,
}) => {
  await save(page, "Claw hammer, storage room, first shelf on the right", "Breaks hard things")
  await save(page, "The spare keys are with the neighbour on the second floor")

  await page.getByRole("searchbox").fill("something to smash these nuts")
  const results = page.getByRole("region", { name: "Closest matches" }).getByRole("listitem")
  await expect(results.first()).toContainText("Claw hammer")

  await results.first().click()
  await page.getByLabel("Note", { exact: true }).fill("Claw hammer, garage")
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("searchbox")).toHaveValue("something to smash these nuts")
  await expect(results.first()).toContainText("garage")

  await results.first().click()
  await page.getByRole("button", { name: "More actions" }).click()
  await page.getByRole("button", { name: "Delete" }).click()
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click()
  await expect(results).toHaveCount(1)

  await page.getByRole("link", { name: "Settings" }).click()
  await page.getByRole("link", { name: "Open the trash" }).click()
  await page.getByRole("button", { name: "Restore" }).click()
  await expect(page.getByText("The trash is empty.")).toBeVisible()
  await page.getByRole("link", { name: "Open", exact: true }).click()
  await expect(page.getByLabel("Note", { exact: true })).toHaveValue("Claw hammer, garage")
})

test("updates a saved note while writing about the same thing, and restores it", async ({
  page,
}) => {
  await save(page, "The spare keys are with the neighbour on the second floor")
  await page.getByRole("link", { name: "New note" }).click()
  const newText = "The neighbour moved out, the spare keys are with my sister"
  await page.getByLabel("Note", { exact: true }).fill(newText)
  await page.getByRole("button", { name: "Update this note" }).click()
  const dialog = page.getByRole("dialog", { name: "Update this note" })
  await dialog.getByRole("button", { name: "Use the new text" }).click()
  await dialog.getByRole("button", { name: "Save" }).click()
  await expect(dialog).toBeHidden()
  await expect(page.getByLabel("Note", { exact: true })).toHaveValue(newText)

  await page.getByRole("button", { name: "More actions" }).click()
  await page.getByRole("button", { name: "Earlier versions" }).click()
  await page.getByRole("button", { name: "Restore this version" }).click()
  await expect(page.getByLabel("Note", { exact: true })).toHaveValue(/second floor/)
  await page.getByRole("button", { name: "Back" }).click()
  await expect(page.getByRole("listitem")).toHaveCount(1)
})

test("finds an item by what it is for, and adds more of it", async ({ page, context }) => {
  await context.grantPermissions(["geolocation"])
  await context.setGeolocation({ latitude: 10, longitude: 20 })
  await page.getByRole("link", { name: "Places" }).click()
  await page.getByLabel("New place").fill("House")
  await page.getByLabel(/I'm there now/).check()
  await page.getByRole("button", { name: "Add" }).click()
  await expect(page.getByRole("link", { name: "House" })).toBeVisible()
  const photo = { name: "hammer.jpg", mimeType: "image/jpeg" }
  const buffer = await page.screenshot({ type: "jpeg" })
  await page.getByRole("button", { name: "Back" }).click()

  await page.getByRole("link", { name: "New item" }).click()
  await page.getByLabel("Choose photos").setInputFiles({ ...photo, buffer })
  await expect(page.getByRole("link", { name: "Show the photo" })).toBeVisible()
  await page.getByLabel("Name").fill("Claw hammer")
  await page.getByRole("button", { name: "One more" }).click()
  await page.getByRole("button", { name: "House" }).click()
  await page.getByLabel("New place in House").fill("Storage room")
  await page.getByRole("button", { name: "Add" }).click()
  await page.getByRole("button", { name: "Choose Storage room" }).click()
  await page.getByLabel("More words to find it by").fill("Breaks hard things")
  await page.getByRole("button", { name: "Save" }).click()

  await page.getByRole("searchbox").fill("something to smash these nuts")
  const result = page.getByRole("region", { name: "Closest matches" }).getByRole("listitem")
  await expect(result).toContainText("2 in House › Storage room")
  await expect(result.locator("img")).not.toHaveJSProperty("naturalWidth", 0)

  await page.getByRole("link", { name: "New item" }).click()
  await page.getByLabel("Name").fill("Hammer")
  await page.getByRole("button", { name: "Increase count" }).click()
  const dialog = page.getByRole("dialog", { name: "Increase count of Claw hammer" })
  await expect(dialog.getByRole("button", { name: "House › Storage room" })).toBeVisible()
  await expect(dialog.getByLabel("How many")).toHaveValue("3")
  await dialog.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("heading", { name: "Item", exact: true })).toBeVisible()
  await expect(page.getByLabel("How many")).toHaveValue("3")
  await page.getByRole("button", { name: "Back" }).click()
  await expect(result).toHaveCount(1)
  await expect(result).toContainText("3 in House › Storage room")
})

test("opens a place with its label after signing in, and adds an item", async ({ page }) => {
  await page.getByRole("link", { name: "Places" }).click()
  await page.getByLabel("New place").fill("Box of cables")
  await page.getByRole("button", { name: "Add" }).click()
  await page.getByRole("link", { name: "Box of cables" }).click()
  await page.getByRole("button", { name: "More actions" }).click()
  await page.getByRole("button", { name: "Print labels…" }).click()
  const label = page.locator(".label-sheets svg")
  const address = await label.getAttribute("aria-label")
  await page.emulateMedia({ media: "print" })
  await expect(label).toBeVisible()
  await expect(page.getByRole("heading")).toBeHidden()
  await page.emulateMedia({ media: null })

  await page.goto("/settings")
  await page.getByRole("button", { name: "Sign out" }).click()
  await expect(page.getByRole("button", { name: "Sign in with a passkey" })).toBeVisible()
  await page.goto(address!)
  await page.getByRole("button", { name: "Sign in with a passkey" }).click()
  await page.getByRole("link", { name: "New item here" }).click()
  await page.getByLabel("Name").fill("HDMI cable")
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("heading", { name: "Box of cables" })).toBeVisible()
  await expect(page.getByRole("listitem")).toContainText("HDMI cable")
  await expect(page.getByRole("listitem")).toContainText("1 here")
})

test("changes the name, signs out, and in again with the passkey", async ({ page }) => {
  await page.getByRole("link", { name: "Settings" }).click()
  await page.getByLabel("Your name").fill(newName())
  await page.getByRole("button", { name: "Change" }).click()
  await expect(page.getByRole("button", { name: "Change" })).toBeDisabled()
  await page.getByRole("button", { name: "Sign out" }).click()
  await page.getByRole("button", { name: "Sign in with a passkey" }).click()
  await expect(page.getByRole("searchbox")).toBeVisible()
})

test("invites someone, who then gets in", async ({ page, browser }) => {
  run(`user promote ${userName}`)
  const guest = newName()
  await page.getByRole("link", { name: "Settings" }).click()
  await page.getByLabel("Name of someone new").fill(guest)
  await page.getByRole("button", { name: "Invite" }).click()
  const link = await page.getByRole("dialog").getByText("/welcome#").textContent()

  const guestPage = await browser.newPage()
  await accept(guestPage, link!, guest)
  await guestPage.close()
})

test("keeps an unsaved note while the connection and the page are gone", async ({ page }) => {
  await page.getByRole("link", { name: "New note" }).click()
  await page.getByLabel("Note", { exact: true }).fill("The ladder is behind the shed")
  await page.reload()
  await expect(page.getByLabel("Note", { exact: true })).toHaveValue(
    "The ladder is behind the shed",
  )

  await page.context().setOffline(true)
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByText("You're offline")).toBeVisible()
  await page.context().setOffline(false)
  await expect(page.getByRole("listitem")).toContainText("The ladder is behind the shed")
})

async function save(page: Page, text: string, context = "") {
  await page.getByRole("link", { name: "New note" }).click()
  await page.getByLabel("Note", { exact: true }).fill(text)
  await page.getByLabel("More words to find it by").fill(context)
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("listitem").first()).toContainText(text)
}
