import { expect, type Page, test } from "@playwright/test"

import { enter } from "./people"

test.beforeEach(async ({ page }) => {
  await enter(page)
  await page.evaluate(() => navigator.serviceWorker.ready)
})

test("keeps a shared text while the person signs in", async ({ page }) => {
  await page.getByRole("link", { name: "Settings" }).click()
  await page.getByRole("button", { name: "Sign out" }).click()
  await expect(page.getByRole("button", { name: "Sign in with a passkey" })).toBeVisible()

  await share(page, "The ladder is behind the shed")
  await page.getByRole("button", { name: "Sign in with a passkey" }).click()
  await expect(page.getByLabel("Note", { exact: true })).toHaveValue(
    "The ladder is behind the shed",
  )
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("listitem")).toContainText("The ladder is behind the shed")
})

test("keeps a shared photo while there is no connection", async ({ page }) => {
  const photo = (await page.screenshot({ type: "jpeg" })).toString("base64")
  await page.context().setOffline(true)
  await share(page, "Breaks hard things", photo)
  await expect(page.getByText("What you shared is kept on this device")).toBeVisible()

  await page.context().setOffline(false)
  await expect(page.getByRole("link", { name: "Show the photo" })).toBeVisible()
  await expect(page.getByLabel("More words to find it by")).toHaveValue("Breaks hard things")
  await page.getByLabel("Name").fill("Claw hammer")
  await page.getByRole("button", { name: "Save" }).click()
  await expect(page.getByRole("listitem")).toContainText("Claw hammer")
  await expect(page.getByText("Shared, not saved yet")).toBeHidden()
})

/** Sends the same request as a phone, which only does it for an installed app. */
async function share(page: Page, text: string, photo?: string) {
  await page.evaluate(
    ([text, photo]) => {
      const form = document.createElement("form")
      Object.assign(form, { method: "post", action: "/share", enctype: "multipart/form-data" })
      const add = (properties: object) =>
        form.append(Object.assign(document.createElement("input"), properties))
      add({ name: "text", value: text })
      if (photo) {
        const bytes = Uint8Array.from(atob(photo), (character) => character.charCodeAt(0))
        const files = new DataTransfer()
        files.items.add(new File([bytes], "photo.jpg", { type: "image/jpeg" }))
        add({ type: "file", name: "photos", files: files.files })
      }
      document.body.append(form)
      form.submit()
    },
    [text, photo] as const,
  )
}
