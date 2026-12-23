import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { beforeEach, expect, test } from "vitest"

import type {
  AccessToken,
  AppRights,
  Me,
  NewAccessToken,
  Person,
  Session,
  SignIn,
} from "@/api/types"
import { openPage } from "@/testing/open-page"
import { failure, FAMILY, PERSONAL, server } from "@/testing/server"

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

const ADA: Me = { id: "u1", name: "ada", is_administrator: false }

let signIns: SignIn[]
let accessTokens: AccessToken[]

beforeEach(() => {
  signIns = [passkey("1", "Phone"), passkey("2", "Laptop")]
  accessTokens = []
  server.use(
    http.get("/api/me", () => HttpResponse.json(ADA)),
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

test("an administrator invites someone, and withdraws the invitation", async () => {
  const ada: Person = { ...ADA, is_administrator: true, can_sign_in: true }
  let people = [ada]
  const invited_until = "2026-12-25T10:00:00Z"
  server.use(
    http.get("/api/me", () => HttpResponse.json({ ...ADA, is_administrator: true })),
    http.get("/api/people", () => HttpResponse.json(people)),
    http.post("/api/people", async ({ request }) => {
      const person = (await request.json()) as { id: string; name: string }
      if (person.name === "ada") return failure("already_exists", 409)
      people = [ada, { ...person, is_administrator: false, can_sign_in: false, invited_until }]
      const link = "https://tesseract.example/welcome#abc123"
      return HttpResponse.json({ user_name: person.name, link, expires_at: invited_until })
    }),
    http.delete("/api/people/:id", ({ params }) => {
      people = people.filter(({ id }) => id !== params.id)
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user } = await openPage("/settings")
  const section = within(await screen.findByRole("region", { name: "People" }))
  expect(await section.findByRole("listitem")).toHaveTextContent("adaYou, administrator")
  expect(section.queryByRole("button", { name: /^Actions/ })).not.toBeInTheDocument()

  const name = section.getByLabelText("Name of someone new")
  await user.type(name, "ada{Enter}")
  expect(await section.findByText("Someone here already has this name.")).toBeVisible()

  await user.clear(name)
  await user.type(name, "ben{Enter}")
  const dialog = within(await screen.findByRole("dialog", { name: "Invitation" }))
  expect(dialog.getByText("https://tesseract.example/welcome#abc123")).toBeVisible()
  await user.click(dialog.getByRole("button", { name: "Done" }))
  expect(screen.queryByText(/abc123/)).not.toBeInTheDocument()
  expect(await section.findByText(/^Not joined yet, link valid until/)).toBeVisible()

  await user.click(section.getByRole("button", { name: "Actions for ben" }))
  await user.click(section.getByRole("button", { name: "Withdraw invitation" }))
  await waitFor(() => expect(section.getAllByRole("listitem")).toHaveLength(1))
})

test("changes the person's name", async () => {
  let me = ADA
  server.use(
    http.get("/api/me", () => HttpResponse.json(me)),
    http.put("/api/me", async ({ request }) => {
      const { name } = (await request.json()) as { name: string }
      if (name === "ben") return failure("already_exists", 409)
      me = { ...me, name }
      return HttpResponse.json(me)
    }),
  )
  const { user } = await openPage("/settings")
  const section = within(await screen.findByRole("region", { name: "Account" }))
  const name = await section.findByLabelText("Your name")
  expect(name).toHaveValue("ada")
  expect(section.getByRole("button", { name: "Change" })).toBeDisabled()

  await user.clear(name)
  await user.type(name, "ben{Enter}")
  expect(await section.findByText("Someone here already has this name.")).toBeVisible()

  await user.clear(name)
  await user.type(name, "Ada L{Enter}")
  await waitFor(() => expect(section.getByRole("button", { name: "Change" })).toBeDisabled())
  expect(me.name).toBe("Ada L")
  expect(section.queryByRole("alert")).not.toBeInTheDocument()
})

test("connects an AI app to the chosen workspaces, changes what it can do, and removes it", async () => {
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
    http.put("/api/access-tokens/:id/rights", async ({ request }) => {
      accessTokens = [{ ...accessTokens[0]!, ...((await request.json()) as AppRights) }]
      return new HttpResponse(null, { status: 204 })
    }),
    http.delete("/api/access-tokens/:id", ({ params }) => {
      accessTokens = accessTokens.filter(({ id }) => id !== params.id)
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user } = await openPage("/settings")
  const section = within(await screen.findByRole("region", { name: "AI apps" }))

  await user.click(section.getByText("Use an access token if the app can't sign in"))
  await user.type(section.getByLabelText("Name of the app"), "Helper")
  await user.click(section.getByLabelText(/^Can see photos/))
  await user.click(section.getByLabelText("Can only search, not save"))
  await user.click(section.getByRole("button", { name: "Connect" }))
  expect(await section.findByText("abc123")).toBeVisible()
  expect(await section.findByRole("listitem")).toHaveTextContent(
    "HelperPersonal and Family, can search, not used yet",
  )

  await user.click(section.getByRole("button", { name: "Done" }))
  expect(section.queryByText(/abc123/)).not.toBeInTheDocument()

  await user.click(section.getByRole("button", { name: "Change" }))
  const dialog = within(screen.getByRole("dialog", { name: "What Helper can do" }))
  await user.click(dialog.getByLabelText("Can only search, not save"))
  expect(dialog.getByLabelText(/^Can change what notes and items say/)).toBeChecked()
  await user.click(dialog.getByLabelText(/^Can delete notes and items/))
  await user.click(dialog.getByRole("button", { name: "Save" }))
  await waitFor(() =>
    expect(section.getByRole("listitem")).toHaveTextContent(
      "can search, save, change texts, and move to other workspaces",
    ),
  )
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument())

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
  expect(screen.queryByRole("region", { name: "People" })).not.toBeInTheDocument()
})

test("signing out forgets unsaved notes", async () => {
  server.use(http.post("/api/sign-out", () => new HttpResponse(null, { status: 204 })))
  const { user, path } = await openPage("/notes/new")
  await user.type(await screen.findByLabelText("Note"), "Private")
  await user.click(screen.getByRole("button", { name: "Back" }))
  await user.click(await screen.findByRole("link", { name: "Settings" }))

  await user.click(
    within(await screen.findByRole("region", { name: "Account" })).getByRole("button", {
      name: "Sign out",
    }),
  )
  await waitFor(() => expect(path()).toBe("/sign-in"))
  await waitFor(() => expect(localStorage.getItem("drafts")).toBe("{}"))
})

test("shows the version of the server", async () => {
  await openPage("/settings")
  expect(await screen.findByText("Tesseract 1.2.3")).toBeVisible()
})
