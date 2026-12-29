import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { openPage } from "@/testing/open-page"
import { FAMILY, note, PERSONAL, server } from "@/testing/server"

test("shows the newest notes, and older ones on request", async () => {
  server.use(
    http.get("/api/workspaces/w1/records", ({ request }) => {
      const after = new URL(request.url).searchParams.get("after")
      return HttpResponse.json(
        after === "first page"
          ? { records: [note("1", "An old note")], next: null }
          : { records: [note("2", "A new note")], next: "first page" },
      )
    }),
  )
  const { user } = await openPage("/")

  expect(await screen.findByText("A new note")).toBeVisible()
  await user.click(screen.getByRole("button", { name: "Show older notes" }))
  expect(await screen.findByText("An old note")).toBeVisible()
  expect(screen.getByText("A new note")).toBeVisible()
  expect(screen.queryByRole("button", { name: "Show older notes" })).not.toBeInTheDocument()
})

test("searches while typing, and keeps the results while a note is open", async () => {
  const questions: unknown[] = []
  server.use(
    http.post("/api/search", async ({ request }) => {
      questions.push(await request.json())
      return HttpResponse.json({ records: [note("1", "Claw hammer")], close: 1 })
    }),
    http.get("/api/workspaces/w1/records/1", () => HttpResponse.json(note("1", "Claw hammer"))),
  )
  const { user } = await openPage("/")

  await user.type(await screen.findByRole("searchbox"), "smash nuts ")
  await user.click(await screen.findByRole("link", { name: /Claw hammer/ }))
  await user.click(screen.getByRole("button", { name: "Back" }))

  expect(await screen.findByRole("searchbox")).toHaveValue("smash nuts ")
  expect(screen.getByRole("link", { name: /Claw hammer/ })).toBeVisible()
  expect(questions).toEqual([{ question: "smash nuts" }])
})

test("searches all workspaces, or only one", async () => {
  const ours = { ...note("2", "Our ladder"), workspace_id: "w2" }
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY])),
    http.post("/api/search", () =>
      HttpResponse.json({ records: [ours, note("1", "My ladder")], close: 2 }),
    ),
    http.post("/api/workspaces/w1/search", () =>
      HttpResponse.json({ records: [note("1", "My ladder")], close: 1 }),
    ),
  )
  const { user } = await openPage("/")

  await user.type(await screen.findByRole("searchbox"), "ladder")
  const result = await screen.findByRole("link", { name: /Our ladder.*Family/ })
  expect(result).toHaveAttribute("href", "/workspaces/w2/notes/2")
  await user.selectOptions(screen.getByLabelText("Search in"), "Personal")
  await waitFor(() => expect(screen.queryByText("Our ladder")).not.toBeInTheDocument())
  expect(screen.getByText("My ladder")).toBeVisible()
})

test("hides what is probably about something else until the person asks for it", async () => {
  server.use(
    http.post("/api/search", async ({ request }) => {
      const { question } = (await request.json()) as { question: string }
      const records = [note("1", "Claw hammer"), note("2", "Umbrella")]
      return HttpResponse.json({ records, close: question === "nails" ? 1 : 0 })
    }),
  )
  const { user } = await openPage("/")
  const searchBox = await screen.findByRole("searchbox")

  await user.type(searchBox, "nails")
  expect(await screen.findByText("Claw hammer")).toBeVisible()
  expect(screen.queryByText("Umbrella")).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "Show less likely matches" }))
  expect(screen.getByText("Umbrella")).toBeVisible()

  await user.clear(searchBox)
  await user.type(searchBox, "passport")
  expect(await screen.findByText("Nothing here seems to match.")).toBeVisible()
  expect(screen.queryByText("Claw hammer")).not.toBeInTheDocument()
  expect(screen.getByRole("button", { name: "Show less likely matches" })).toBeVisible()
})

test("switches the workspace, and remembers it", async () => {
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY])),
    http.get("/api/workspaces/w1/records", () =>
      HttpResponse.json({ records: [note("1", "My note")] }),
    ),
    http.get("/api/workspaces/w2/records", () =>
      HttpResponse.json({ records: [note("2", "Our note")] }),
    ),
  )
  const { user } = await openPage("/")

  expect(await screen.findByText("My note")).toBeVisible()
  await user.selectOptions(screen.getByLabelText("Workspace"), "Family")
  expect(await screen.findByText("Our note")).toBeVisible()
  expect(screen.queryByText("My note")).not.toBeInTheDocument()
  // Readers cannot add notes.
  expect(screen.queryByRole("link", { name: "New note" })).not.toBeInTheDocument()
  expect(localStorage.getItem("workspace")).toBe("w2")
})

test("asks to sign in when there is no session", async () => {
  server.use(
    http.get("/api/workspaces", () =>
      HttpResponse.json({ code: "not_signed_in" }, { status: 401 }),
    ),
  )
  const { path } = await openPage("/")
  expect(await screen.findByRole("button", { name: "Sign in with a passkey" })).toBeVisible()
  expect(path()).toBe("/sign-in")
})

test("offers to try again when the server stays unreachable", async () => {
  server.use(http.get("/api/workspaces", () => HttpResponse.error()))
  const { user } = await openPage("/")

  const alert = await screen.findByRole("alert")
  expect(alert).toHaveTextContent("Can't reach Tesseract")
  server.resetHandlers()
  await user.click(within(alert).getByRole("button", { name: "Try again" }))
  expect(await screen.findByRole("searchbox")).toBeVisible()
})
