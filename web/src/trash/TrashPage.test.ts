import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import type { DeletedNote } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, note, PERSONAL, server } from "@/testing/server"

const deletedNote = (id: string, text: string): DeletedNote => ({
  ...note(id, text),
  deleted_at: "2026-12-23T10:00:00Z",
  expires_at: "2027-01-22T10:00:00Z",
})

test("restores a note, and offers to open it", async () => {
  let trash = [
    deletedNote("1", "Claw hammer"),
    { ...deletedNote("2", "Our ladder"), workspace_id: "w2" },
  ]
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY])),
    http.get("/api/trash", () => HttpResponse.json({ records: trash, next: null })),
    http.post("/api/workspaces/w1/trash/1/restore", () => {
      trash = trash.slice(1)
      return HttpResponse.json(note("1", "Claw hammer"))
    }),
  )
  const { user } = await openPage("/trash")

  const [hammer, ladder] = await screen.findAllByRole("listitem")
  expect(ladder).toHaveTextContent(/Family · Kept until .*2027/)
  await user.click(within(hammer!).getByRole("button", { name: "Restore" }))
  const link = await screen.findByRole("link", { name: "Open" })
  expect(link).toHaveAttribute("href", "/workspaces/w1/notes/1")
  await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(1))
})

test("deletes for good only after a confirmation", async () => {
  let trash = [deletedNote("1", "Claw hammer")]
  server.use(
    http.get("/api/trash", () => HttpResponse.json({ records: trash, next: null })),
    http.delete("/api/workspaces/w1/trash/1", () => {
      trash = []
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user } = await openPage("/trash")

  await user.click(await screen.findByRole("button", { name: "Delete now" }))
  expect(trash).toHaveLength(1)
  const dialog = within(screen.getByRole("dialog"))
  await user.click(dialog.getByRole("button", { name: "Delete now" }))
  expect(await screen.findByText("The trash is empty.")).toBeVisible()
})
