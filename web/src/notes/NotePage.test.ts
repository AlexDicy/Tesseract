import { cleanup, screen, waitFor } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { openPage } from "@/testing/open-page"
import { FAMILY, note, server } from "@/testing/server"

const RECORD = "/api/workspaces/w1/records/1"
const hammer = note("1", "Claw hammer", "Breaks things")

test("undoes changes without saving", async () => {
  server.use(http.get(RECORD, () => HttpResponse.json(hammer)))
  const { user } = await openPage("/notes/1")

  const text = await screen.findByLabelText("Note")
  await user.type(text, ", garage")
  await user.click(screen.getByRole("button", { name: "Discard changes" }))
  expect(text).toHaveValue("Claw hammer")
  expect(screen.queryByRole("button", { name: "Discard changes" })).not.toBeInTheDocument()
})

test("warns when an unsaved change would replace a newer version", async () => {
  server.use(http.get(RECORD, () => HttpResponse.json(hammer)))
  const { user } = await openPage("/notes/1")
  await user.type(await screen.findByLabelText("Note"), ", garage")

  server.use(
    http.get(RECORD, () =>
      HttpResponse.json({ ...hammer, text: "Sledgehammer", updated_at: "2026-12-23T10:00:00Z" }),
    ),
  )
  cleanup()
  await openPage("/notes/1")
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
  const { user, path } = await openPage("/notes/1")

  await user.click(await screen.findByRole("button", { name: "Delete" }))
  await user.click(screen.getByRole("button", { name: "Cancel" }))
  expect(isDeleted).toBe(false)

  await user.click(screen.getByRole("button", { name: "Delete" }))
  await user.click(screen.getAllByRole("button", { name: "Delete" }).at(-1)!)
  await waitFor(() => expect(path()).toBe("/"))
  expect(isDeleted).toBe(true)
})

test("readers see the note without fields", async () => {
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([FAMILY])),
    http.get("/api/workspaces/w2/records/1", () => HttpResponse.json(hammer)),
  )
  await openPage("/notes/1")
  expect(await screen.findByText("Claw hammer")).toBeVisible()
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument()
})
