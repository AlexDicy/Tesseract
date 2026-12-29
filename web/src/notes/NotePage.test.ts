import { cleanup, screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import type { Note } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, failure, note, PERSONAL, server, SHED } from "@/testing/server"

const PAGE = "/workspaces/w1/notes/1"
const EDITOR = `${PAGE}/edit`
const RECORD = "/api/workspaces/w1/records/1"
const hammer = note("1", "Claw hammer", "Breaks things")

test("shows a note with its links, and edits it on request", async () => {
  const text = "The recipe (https://example.com/focaccia). Double the salt"
  let saved = note("1", text)
  server.use(
    http.get(RECORD, () => HttpResponse.json(saved)),
    http.put(RECORD, async ({ request }) => {
      saved = { ...saved, ...((await request.json()) as Partial<Note>) }
      return HttpResponse.json(saved)
    }),
  )
  const { user } = await openPage(PAGE)
  const link = await screen.findByRole("link", { name: "https://example.com/focaccia" })
  expect(link).toHaveAttribute("href", "https://example.com/focaccia")
  expect(link.parentElement).toHaveTextContent(text)
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument()

  await user.click(screen.getByRole("link", { name: "Edit" }))
  await user.type(await screen.findByLabelText("Note"), "!")
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(saved.text).toBe(`${text}!`))
})

test("saves changed counts by itself, and keeps what someone else changed", async () => {
  const item = { ...hammer, stock: [{ count: 2 }] }
  const changes: unknown[] = []
  server.use(
    http.get(RECORD, () => HttpResponse.json(item)),
    http.put(RECORD, async ({ request }) => {
      const change = (await request.json()) as Partial<Note>
      changes.push(change)
      return HttpResponse.json({ ...item, ...change })
    }),
  )
  const { user, path } = await openPage(PAGE)
  await user.click(await screen.findByRole("button", { name: "One more" }))
  await user.click(screen.getByRole("button", { name: "One more" }))
  item.text = "Claw hammer, red"
  // Also if the person leaves at once.
  await user.click(screen.getByRole("button", { name: "Back" }))
  expect(path()).toBe("/")
  await waitFor(() =>
    expect(changes).toMatchObject([{ text: "Claw hammer, red", stock: [{ count: 4 }] }]),
  )
})

test("goes back to the saved count if the new one is refused", async () => {
  server.use(
    http.get(RECORD, () => HttpResponse.json({ ...hammer, stock: [{ count: 2 }] })),
    http.put(RECORD, () => failure("not_allowed", 403)),
  )
  const { user } = await openPage(PAGE)
  await user.click(await screen.findByRole("button", { name: "One more" }))
  expect(screen.getByLabelText("How many")).toHaveValue(3)
  expect(await screen.findByRole("alert", {}, { timeout: 2000 })).toBeVisible()
  expect(screen.getByLabelText("How many")).toHaveValue(2)
})

test("shows the photos on the whole screen", async () => {
  server.use(
    http.get(RECORD, () => HttpResponse.json({ ...hammer, photo_ids: ["p1", "p2"] })),
    http.get(`${RECORD}/codes`, () => HttpResponse.json({ codes: [] })),
  )
  const { user } = await openPage(PAGE)
  const photos = await screen.findAllByRole("button", { name: "Show the photo" })
  await user.click(photos[1]!)
  const viewer = within(screen.getByRole("dialog", { name: "Photos" }))
  expect(await viewer.findByRole("img", { name: "Photo 2 of 2" })).toHaveAttribute(
    "src",
    "/api/workspaces/w1/photos/p2?size=large",
  )
})

test("undoes changes without saving", async () => {
  server.use(http.get(RECORD, () => HttpResponse.json(hammer)))
  const { user } = await openPage(EDITOR)

  const text = await screen.findByLabelText("Note")
  await user.type(text, ", garage")
  await user.click(screen.getByRole("button", { name: "Discard changes" }))
  expect(text).toHaveValue("Claw hammer")
  expect(screen.queryByRole("button", { name: "Discard changes" })).not.toBeInTheDocument()
})

test("warns when an unsaved change would replace a newer version", async () => {
  server.use(http.get(RECORD, () => HttpResponse.json(hammer)))
  const { user } = await openPage(EDITOR)
  await user.type(await screen.findByLabelText("Note"), ", garage")
  await user.click(screen.getByRole("button", { name: "Back" }))

  server.use(
    http.get(RECORD, () =>
      HttpResponse.json({ ...hammer, text: "Sledgehammer", updated_at: "2026-12-23T10:00:00Z" }),
    ),
  )
  cleanup()
  const page = await openPage(PAGE)
  expect(await screen.findByText("Sledgehammer")).toBeVisible()
  await page.user.click(screen.getByRole("button", { name: "Continue editing" }))
  expect(await screen.findByText(/changed somewhere else/)).toBeVisible()
  expect(screen.getByLabelText("Note")).toHaveValue("Claw hammer, garage")
})

test("deletes only after a confirmation", async () => {
  let isDeleted = false
  server.use(
    http.get(RECORD, () => HttpResponse.json(hammer)),
    http.delete(RECORD, () => {
      isDeleted = true
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user, path } = await openPage(PAGE)

  const askToDelete = async () => {
    await user.click(await screen.findByRole("button", { name: "More actions" }))
    await user.click(screen.getByRole("button", { name: "Delete" }))
    return within(screen.getByRole("dialog"))
  }
  await user.click((await askToDelete()).getByRole("button", { name: "Cancel" }))
  expect(isDeleted).toBe(false)

  await user.click((await askToDelete()).getByRole("button", { name: "Delete" }))
  await waitFor(() => expect(path()).toBe("/"))
  expect(isDeleted).toBe(true)
})

test("moves to another workspace once the changes are saved or discarded", async () => {
  const moved = { ...hammer, workspace_id: "w3" }
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY, SHED])),
    http.get(RECORD, () => HttpResponse.json(hammer)),
    http.post(`${RECORD}/move`, async ({ request }) => {
      expect(await request.json()).toEqual({ workspace_id: "w3" })
      return HttpResponse.json(moved)
    }),
    http.get("/api/workspaces/w3/records/1", () => HttpResponse.json(moved)),
  )
  const editor = await openPage(EDITOR)
  await editor.user.type(await screen.findByLabelText("Note"), "!")
  cleanup()

  const { user, path } = await openPage(PAGE)
  const askToMove = async () => {
    await user.click(await screen.findByRole("button", { name: "More actions" }))
    await user.click(screen.getByRole("button", { name: "Move to workspace…" }))
    return within(screen.getByRole("dialog"))
  }

  const refused = await askToMove()
  expect(refused.getByText("Save or discard your changes first.")).toBeVisible()
  await user.click(refused.getByRole("button", { name: "Cancel" }))
  await user.click(screen.getByRole("button", { name: "Discard changes" }))

  const dialog = await askToMove()
  // Readers cannot add notes there.
  expect(dialog.queryByRole("button", { name: "Family" })).not.toBeInTheDocument()
  await user.click(dialog.getByRole("button", { name: "Shed" }))
  await waitFor(() => expect(path()).toBe("/workspaces/w3/notes/1"))
  expect(await screen.findByText("Shed")).toBeVisible()
})

test("readers cannot edit", async () => {
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([FAMILY])),
    http.get("/api/workspaces/w2/records/1", () => HttpResponse.json(hammer)),
  )
  await openPage("/workspaces/w2/notes/1/edit")
  expect(await screen.findByText("Claw hammer")).toBeVisible()
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument()
  expect(screen.queryByRole("button", { name: "More actions" })).not.toBeInTheDocument()
})

test("removes a code that was read from a photo", async () => {
  let codes = [
    { id: "c1", format: "Code 128", text: "SN-4711" },
    { id: "c2", format: "QR Code", text: "https://example.com/manual" },
  ]
  server.use(
    http.get(RECORD, () => HttpResponse.json({ ...hammer, photo_ids: ["p1"] })),
    http.get(`${RECORD}/codes`, () => HttpResponse.json({ codes })),
    http.delete(`${RECORD}/codes/:id`, ({ params }) => {
      codes = codes.filter(({ id }) => id !== params.id)
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user } = await openPage(PAGE)

  const read = within(await screen.findByRole("region", { name: "Read from the photos" }))
  expect(read.getByRole("link")).toHaveAttribute("href", "https://example.com/manual")
  await user.click(read.getAllByRole("button", { name: "Remove" })[0]!)
  const dialog = within(screen.getByRole("dialog"))
  await user.click(dialog.getByRole("button", { name: "Remove" }))
  await waitFor(() => expect(read.queryByText("SN-4711")).not.toBeInTheDocument())
  expect(read.getByRole("link")).toBeVisible()
})
