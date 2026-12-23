import { screen, waitFor } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import type { AskingApp } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { failure, FAMILY, PERSONAL, server } from "@/testing/server"

const PAGE = "/authorize?client_id=https://app.example/client.json&state=a%26b"

const asks = (app: Partial<AskingApp> = {}) =>
  http.get("/api/authorization", ({ request }) => {
    expect(new URL(request.url).searchParams.get("state")).toBe("a&b")
    return HttpResponse.json({
      name: "Helper",
      website: "app.example",
      redirect_host: "app.example",
      is_local: false,
      refuse_url: "#refused",
      ...app,
    })
  })

test("lets an app use one workspace, and returns to the app", async () => {
  let permission: unknown
  server.use(
    asks(),
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY])),
    http.post("/api/workspaces/w2/authorizations", async ({ request }) => {
      expect(new URL(request.url).searchParams.get("state")).toBe("a&b")
      permission = await request.json()
      return HttpResponse.json({ url: "#allowed" })
    }),
  )
  const { user } = await openPage(PAGE)
  expect(await screen.findByRole("heading", { name: "Let Helper use your notes?" })).toBeVisible()
  expect(screen.getByText("app.example")).toBeVisible()
  expect(screen.queryByText(/This gives access to/)).not.toBeInTheDocument()

  await user.selectOptions(screen.getByLabelText("Workspace"), "Family")
  await user.click(screen.getByLabelText("Can only search, not save"))
  await user.click(screen.getByRole("button", { name: "Allow" }))
  await waitFor(() => expect(location.hash).toBe("#allowed"))
  expect(permission).toEqual({ read_only: true })
})

test("warns if another website gets access, and can refuse", async () => {
  server.use(asks({ redirect_host: "elsewhere.example" }))
  const { user } = await openPage(PAGE)
  expect(await screen.findByText(/This gives access to another website/)).toHaveTextContent(
    "elsewhere.example",
  )
  await user.click(screen.getByRole("button", { name: "Don't allow" }))
  expect(location.hash).toBe("#refused")
})

test("comes back after signing in", async () => {
  server.use(http.get("/api/workspaces", () => failure("not_signed_in", 401), { once: true }))
  const { path } = await openPage(PAGE)
  await waitFor(() => expect(path()).toBe("/sign-in"))

  server.use(asks())
  const afterProvider = await openPage("/")
  expect(afterProvider.path()).toBe(PAGE)
  expect((await openPage("/")).path()).toBe("/")
})

test("explains that a request is not valid", async () => {
  server.use(http.get("/api/authorization", () => failure("invalid", 400)))
  await openPage("/authorize")
  expect(await screen.findByRole("heading", { name: "This app can't connect" })).toBeVisible()
})
