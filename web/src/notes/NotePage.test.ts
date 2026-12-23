import { cleanup, screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { openPage } from "@/testing/open-page"
import { FAMILY, note, PERSONAL, server, SHED } from "@/testing/server"

const PAGE = "/workspaces/w1/notes/1"
const RECORD = "/api/workspaces/w1/records/1"
const hammer = note("1", "Claw hammer", "Breaks things")

test("undoes changes without saving", async () => {
  server.use(http.get(RECORD, () => HttpResponse.json(hammer)))
  const { user } = await openPage(PAGE)

  const text = await screen.findByLabelText("Note")
  await user.type(text, ", garage")
  await user.click(screen.getByRole("button", { name: "Discard changes" }))
  expect(text).toHaveValue("Claw hammer")
  expect(screen.queryByRole("button", { name: "Discard changes" })).not.toBeInTheDocument()
})

test("warns when an unsaved change would replace a newer version", async () => {
  server.use(http.get(RECORD, () => HttpResponse.json(hammer)))
  const { user } = await openPage(PAGE)
  await user.type(await screen.findByLabelText("Note"), ", garage")

  server.use(
    http.get(RECORD, () =>
      HttpResponse.json({ ...hammer, text: "Sledgehammer", updated_at: "2026-12-23T10:00:00Z" }),
    ),
  )
  cleanup()
  await openPage(PAGE)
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
  const { user, path } = await openPage(PAGE)
  const askToMove = async () => {
    await user.click(await screen.findByRole("button", { name: "More actions" }))
    await user.click(screen.getByRole("button", { name: "Move to workspace…" }))
    return within(screen.getByRole("dialog"))
  }

  await user.type(await screen.findByLabelText("Note"), "!")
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

test("readers see the note without fields", async () => {
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([FAMILY])),
    http.get("/api/workspaces/w2/records/1", () => HttpResponse.json(hammer)),
  )
  await openPage("/workspaces/w2/notes/1")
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
