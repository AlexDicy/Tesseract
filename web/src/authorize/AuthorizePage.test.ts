import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import type { AskingApp } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { failure, FAMILY, PERSONAL, server, SHED } from "@/testing/server"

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

test("lets an app use the chosen workspaces, and returns to the app", async () => {
  let permission: unknown
  server.use(
    asks(),
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY, SHED])),
    http.post("/api/workspaces/w3/authorizations", async ({ request }) => {
      expect(new URL(request.url).searchParams.get("state")).toBe("a&b")
      permission = await request.json()
      return HttpResponse.json({ url: "#allowed" })
    }),
  )
  const { user } = await openPage(PAGE)
  expect(await screen.findByRole("heading", { name: "Let Helper use your notes?" })).toBeVisible()
  expect(screen.getByText("app.example")).toBeVisible()
  expect(screen.queryByText(/This gives access to/)).not.toBeInTheDocument()

  const destination = screen.getByLabelText(/^Saves in/)
  expect(destination).toHaveValue("w1")
  // Readers cannot save there.
  expect(within(destination).queryByText("Family")).not.toBeInTheDocument()

  const [personal, family, shed] = ["Personal", "Family", "Shed"].map((name) =>
    screen.getByRole("checkbox", { name }),
  )
  await user.click(personal!)
  expect(screen.queryByLabelText(/^Saves in/)).not.toBeInTheDocument()
  await user.click(family!)
  await user.click(shed!)
  expect(screen.getByRole("button", { name: "Allow" })).toBeDisabled()
  await user.click(family!)
  await user.click(shed!)
  await user.click(screen.getByLabelText(/^Can see photos/))
  await user.click(screen.getByLabelText(/^Can move notes and items/))
  await user.click(screen.getByRole("button", { name: "Allow" }))
  await waitFor(() => expect(location.hash).toBe("#allowed"))
  expect(permission).toEqual({
    read_only: false,
    can_change_texts: true,
    can_see_photos: false,
    can_delete_and_restore: true,
    can_move: false,
    other_workspace_ids: ["w2"],
  })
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
