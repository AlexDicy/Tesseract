import { screen } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { openPage } from "@/testing/open-page"
import { failure, server } from "@/testing/server"

test("hides the invitation's token, but still knows it after a provider failed", async () => {
  const tokens: unknown[] = []
  server.use(
    http.get("/api/sign-in", () => HttpResponse.json({ provider: "Google" })),
    http.post("/api/invitation", async ({ request }) => {
      tokens.push(await request.json())
      return HttpResponse.json({ user_name: "ada", expires_at: "2026-12-25T10:00:00Z" })
    }),
  )
  const { path } = await openPage("/welcome#secret")
  expect(await screen.findByRole("heading", { name: "Welcome, ada" })).toBeVisible()
  expect(path()).toBe("/welcome")

  await openPage("/welcome?error=already_linked")
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "This Google account is already linked to someone.",
  )
  expect(tokens).toEqual([{ token: "secret" }, { token: "secret" }])
})

test("explains that an invitation is used up", async () => {
  server.use(http.post("/api/invitation", () => failure("not_found", 404)))
  await openPage("/welcome#old")
  expect(await screen.findByRole("heading", { name: /no longer valid/ })).toBeVisible()
  expect(screen.getByRole("link", { name: "sign in" })).toBeVisible()
})
