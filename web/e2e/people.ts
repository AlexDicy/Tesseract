import { execSync } from "node:child_process"

import { expect, type Page } from "@playwright/test"

const COMMAND = process.env.TESSERACT_COMMAND ?? "docker compose exec -T tesseract tesseract"

/** As a new user, with an invitation and a passkey. Returns their name. */
export async function enter(page: Page) {
  const name = newName()
  const link = /http\S+/.exec(run(`user add ${name}`))?.[0]
  await accept(page, link!, name)
  return name
}

export async function accept(page: Page, invitation: string, name: string) {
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
  await page.goto(invitation)
  await expect(page.getByRole("heading")).toHaveText(`Welcome, ${name}`)
  await expect(page).toHaveURL("/welcome")
  await page.getByRole("button", { name: "Create a passkey" }).click()
  await expect(page.getByRole("searchbox")).toBeVisible()
}

export const newName = () => `test-${crypto.randomUUID().slice(0, 8)}`
export const run = (command: string) => execSync(`${COMMAND} ${command}`).toString()
