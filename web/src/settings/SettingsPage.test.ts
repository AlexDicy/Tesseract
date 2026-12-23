import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { beforeEach, expect, test } from "vitest"

import type { AccessToken, NewAccessToken, Session, SignIn } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, PERSONAL, server } from "@/testing/server"

const TIME = "2026-12-22T10:00:00Z"
const passkey = (id: string, name: string): SignIn => ({
  id,
  name,
  kind: "passkey",
  created_at: TIME,
})
const session = (id: string, user_agent: string, current: boolean): Session => ({
  id,
  user_agent,
  current,
  created_at: TIME,
  last_used_at: TIME,
})

let signIns: SignIn[]
let accessTokens: AccessToken[]

beforeEach(() => {
  signIns = [passkey("1", "Phone"), passkey("2", "Laptop")]
  accessTokens = []
  server.use(
    http.get("/api/me", () => HttpResponse.json({ id: "u1", name: "ada" })),
    http.get("/api/sign-ins", () => HttpResponse.json(signIns)),
    http.get("/api/access-tokens", () => HttpResponse.json(accessTokens)),
    http.get("/api/sessions", () =>
      HttpResponse.json([
        session("s1", "Mozilla/5.0 (Linux; Android 16) Chrome/148.0 Safari/537.36", true),
        session("s2", "Mozilla/5.0 (Windows NT 10.0) Chrome/148.0 Safari/537.36 Edg/148.0", false),
      ]),
    ),
  )
})

test("removes a passkey, but never the last one", async () => {
  server.use(
    http.delete("/api/sign-ins/1", () => {
      signIns = signIns.filter(({ id }) => id !== "1")
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user } = await openPage("/settings")
  const section = within(await screen.findByRole("region", { name: "Ways to sign in" }))

  await user.click((await section.findAllByRole("button", { name: "Remove" }))[0]!)
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Remove" }))

  expect(await section.findByText(/You have only one/)).toBeVisible()
  expect(section.queryByText("Phone")).not.toBeInTheDocument()
  expect(section.queryByRole("button", { name: "Remove" })).not.toBeInTheDocument()
})

test("connects an AI app to the chosen workspaces, and removes it", async () => {
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY])),
    http.post("/api/workspaces/w1/access-tokens", async ({ request }) => {
      const token = (await request.json()) as NewAccessToken
      expect(token.other_workspace_ids).toEqual(["w2"])
      accessTokens = [
        {
          ...token,
          workspace_name: "Personal",
          other_workspace_names: ["Family"],
          created_at: TIME,
        },
      ]
      return HttpResponse.json({ secret: "abc123" }, { status: 201 })
    }),
    http.delete("/api/access-tokens/:id", ({ params }) => {
      accessTokens = accessTokens.filter(({ id }) => id !== params.id)
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user } = await openPage("/settings")
  const section = within(await screen.findByRole("region", { name: "AI apps" }))

  await user.click(section.getByText("Use an access token instead"))
  await user.click(section.getByLabelText("Can only search, not save"))
  await user.click(section.getByRole("button", { name: "Connect" }))
  expect(await section.findByText(/^claude mcp add .*\/mcp .*Bearer abc123"$/)).toBeVisible()
  expect(await section.findByRole("listitem")).toHaveTextContent(
    "Claude CodePersonal and Family, can search, not used yet",
  )

  await user.click(section.getByRole("button", { name: "Done" }))
  expect(section.queryByText(/abc123/)).not.toBeInTheDocument()

  await user.click(section.getByRole("button", { name: "Remove" }))
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Remove" }))
  await waitFor(() => expect(section.queryByRole("listitem")).not.toBeInTheDocument())
})

test("lists the browsers, and signs out only others", async () => {
  await openPage("/settings")
  const section = within(await screen.findByRole("region", { name: "Signed-in browsers" }))
  const [current, other] = await section.findAllByRole("listitem")
  expect(current).toHaveTextContent("Chrome on AndroidThis browser")
  expect(within(current!).queryByRole("button")).not.toBeInTheDocument()
  expect(other).toHaveTextContent("Edge on Windows")
  expect(within(other!).getByRole("button", { name: "Sign out" })).toBeVisible()
})

test("signing out forgets unsaved notes", async () => {
  server.use(http.post("/api/sign-out", () => new HttpResponse(null, { status: 204 })))
  const { user, path } = await openPage("/notes/new")
  await user.type(await screen.findByLabelText("Note"), "Private")
  await user.click(screen.getByRole("button", { name: "Back" }))
  await user.click(await screen.findByRole("link", { name: "Settings" }))

  await user.click(
    within(await screen.findByRole("region", { name: "Account" })).getByRole("button"),
  )
  await waitFor(() => expect(path()).toBe("/sign-in"))
  await waitFor(() => expect(localStorage.getItem("drafts")).toBe("{}"))
})
