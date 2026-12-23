import { screen, waitFor } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { openPage } from "@/testing/open-page"
import { failure, note, server } from "@/testing/server"

const RECORDS = "/api/workspaces/w1/records"

interface Sent {
  id: string
  text: string
  context: string
}

const textField = () => screen.findByLabelText("Note")
const saveButton = () => screen.getByRole("button", { name: "Save" })

test("repeats a save with the same id after a lost connection", async () => {
  const sent: Sent[] = []
  server.use(
    http.post(RECORDS, async ({ request }) => {
      sent.push((await request.json()) as Sent)
      if (sent.length === 1) return HttpResponse.error()
      return HttpResponse.json(note("1", "The ladder is in the garage", "Attic"))
    }),
  )
  const { user, path } = await openPage("/notes/new")

  await user.type(await textField(), "The ladder is in the garage")
  await user.type(screen.getByLabelText(/More words/), "Attic")
  await user.click(saveButton())

  await waitFor(() => expect(path()).toBe("/"))
  expect(sent[0]).toMatchObject({ text: "The ladder is in the garage", context: "Attic" })
  expect(sent[1]).toEqual(sent[0])
  expect(await screen.findByRole("link", { name: "New note" })).toBeVisible()
})

test("keeps the text when saving fails", async () => {
  server.use(http.post(RECORDS, () => failure("contains_secret", 422)))
  const { user } = await openPage("/notes/new")

  await user.type(await textField(), "My password")
  await user.click(saveButton())
  expect(await screen.findByRole("alert")).toHaveTextContent("where the secret is kept")

  await user.click(screen.getByRole("button", { name: "Back" }))
  await user.click(await screen.findByRole("link", { name: "Continue note" }))
  expect(await textField()).toHaveValue("My password")
})

test("saves the latest text when an earlier attempt had worked without an answer", async () => {
  let updated: unknown
  server.use(
    http.post(RECORDS, () => HttpResponse.json(note("1", "Old text"))),
    http.put(`${RECORDS}/:id`, async ({ request }) => {
      updated = await request.json()
      return HttpResponse.json(note("1", "New text"))
    }),
  )
  const { user, path } = await openPage("/notes/new")

  await user.type(await textField(), "New text")
  await user.click(saveButton())
  await waitFor(() => expect(path()).toBe("/"))
  expect(updated).toMatchObject({ text: "New text", context: "" })
})
