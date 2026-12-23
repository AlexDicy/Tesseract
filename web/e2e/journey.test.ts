import { execSync } from "node:child_process"

import { expect, type Page, test } from "@playwright/test"

const COMMAND = process.env.TESSERACT_COMMAND ?? "docker compose exec -T tesseract tesseract"

test.beforeEach(({ page }) => enter(page))

test("saves a note, finds it by its meaning, changes and deletes it", async ({ page }) => {
  await save(page, "Claw hammer, storage room, first shelf on the right", "Breaks hard things")
  await save(page, "The spare keys are with the neighbour on the second floor")

  await page.getByRole("searchbox").fill("something to smash these nuts")
  const results = page.getByRole("region", { name: "Closest notes" }).getByRole("listitem")
  await expect(results.first()).toContainText("Claw hammer")

  await results.first().click()
  await page.getByLabel("Note", { exact: true }).fill("Claw hammer, garage")
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("searchbox")).toHaveValue("something to smash these nuts")
  await expect(results.first()).toContainText("garage")

  await results.first().click()
  await page.getByRole("button", { name: "Delete" }).click()
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click()
  await expect(results).toHaveCount(1)
})

test("signs out, and in again with the passkey", async ({ page }) => {
  await page.getByRole("link", { name: "Settings" }).click()
  await page.getByRole("button", { name: "Sign out" }).click()
  await page.getByRole("button", { name: "Sign in with a passkey" }).click()
  await expect(page.getByRole("searchbox")).toBeVisible()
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

/** As a new user, with an invitation and a passkey. */
async function enter(page: Page) {
  const devTools = await page.context().newCDPSession(page)
  await devTools.send("WebAuthn.enable")
  await devTools.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
    },
  })

  const name = `test-${crypto.randomUUID().slice(0, 8)}`
  const link = /http\S+/.exec(execSync(`${COMMAND} user add ${name}`).toString())?.[0]
  await page.goto(link!)
  await expect(page.getByRole("heading")).toHaveText(`Welcome, ${name}`)
  await expect(page).toHaveURL("/welcome")
  await page.getByRole("button", { name: "Create a passkey" }).click()
  await expect(page.getByRole("searchbox")).toBeVisible()
}

async function save(page: Page, text: string, context = "") {
  await page.getByRole("link", { name: "New note" }).click()
  await page.getByLabel("Note", { exact: true }).fill(text)
  await page.getByLabel("More words to find it by").fill(context)
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("listitem").first()).toContainText(text)
}
