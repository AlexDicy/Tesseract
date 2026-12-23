import { screen, waitFor } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import type { Note } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, note, PERSONAL, server, SHED } from "@/testing/server"

import { receive } from "./inbox"

function share(fields: Record<string, string>) {
  const form = new FormData()
  for (const [name, value] of Object.entries(fields)) form.set(name, value)
  return receive(form)
}

test("saves what was shared once, without repeating a link", async () => {
  const saved: Note[] = []
  server.use(
    http.post("/api/workspaces/w1/records", async ({ request }) => {
      const change = (await request.json()) as Note
      saved.push(change)
      return HttpResponse.json({ ...note(change.id, change.text), ...change })
    }),
  )
  const link = "https://example.com/ladder"
  const id = await share({ title: "Ladder", text: `Look at this: ${link}`, url: link })
  const { user, path } = await openPage("/")

  await user.click(await screen.findByRole("link", { name: /Ladder/ }))
  await user.click(await screen.findByRole("button", { name: "Save" }))
  await waitFor(() => expect(path()).toBe("/"))
  expect(saved).toMatchObject([{ id, text: `Ladder\nLook at this: ${link}` }])
  await waitFor(() => expect(screen.queryByText("Shared, not saved yet")).not.toBeInTheDocument())

  await openPage(`/shared/${id}`)
  expect(await screen.findByText(/already saved or discarded/)).toBeVisible()
})

test("saves in a workspace that the person can change, and keeps the words when switching", async () => {
  server.use(http.get("/api/workspaces", () => HttpResponse.json([FAMILY, PERSONAL, SHED])))
  const id = await share({ text: "The ladder" })
  const { user } = await openPage(`/shared/${id}`)

  await user.type(await screen.findByLabelText("Note"), " is in the shed")
  const workspaces = screen.getByLabelText("Workspace")
  expect(workspaces).toHaveValue("w1")
  expect(screen.queryByRole("option", { name: "Family" })).not.toBeInTheDocument()
  await user.selectOptions(workspaces, "Shed")

  await waitFor(() => expect(screen.getByLabelText("Workspace")).toHaveValue("w3"))
  expect(await screen.findByLabelText("Note")).toHaveValue("The ladder is in the shed")
})

test("forgets what the person discards", async () => {
  const id = await share({ text: "The ladder" })
  const { user, path } = await openPage(`/shared/${id}`)

  await user.click(await screen.findByRole("button", { name: "Discard" }))
  await user.click(screen.getAllByRole("button", { name: "Discard" }).at(-1)!)
  await waitFor(() => expect(path()).toBe("/"))
  expect(await screen.findByRole("link", { name: "New note" })).toBeVisible()
  expect(screen.queryByText("Shared, not saved yet")).not.toBeInTheDocument()
})
