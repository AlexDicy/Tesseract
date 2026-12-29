import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { openPage } from "@/testing/open-page"
import { FAMILY, failure, note, PERSONAL, server } from "@/testing/server"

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

test("updates an existing note instead of saving another", async () => {
  const saved = note("1", "The plumber's number is 111", "Pipes")
  const readOnly = { ...note("2", "Plumber recommended by Ben"), workspace_id: "w2" }
  let updated: unknown
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY])),
    http.post("/api/similar-notes", () => HttpResponse.json({ records: [saved, readOnly] })),
    http.get(`${RECORDS}/1`, () => HttpResponse.json(saved)),
    http.put(`${RECORDS}/1`, async ({ request }) => {
      updated = await request.json()
      return HttpResponse.json({ ...saved, text: "The plumber's number is 222" })
    }),
  )
  const { user, path } = await openPage("/notes/new")
  await user.type(await textField(), "The plumber's number is 222")

  const similar = await screen.findByRole("region", { name: "Already saved about this?" })
  await user.click(within(similar).getByRole("button", { name: "Show 1 more" }))
  const [first, second] = within(similar).getAllByRole("listitem")
  expect(within(second!).queryByRole("button")).not.toBeInTheDocument()
  await user.click(within(first!).getByRole("button", { name: "Update this note" }))

  const dialog = within(screen.getByRole("dialog", { name: "Update this note" }))
  const text = await dialog.findByLabelText("Note")
  const save = dialog.getByRole("button", { name: "Save" })
  expect(text).toHaveValue(saved.text)
  expect(save).toBeDisabled()
  await user.click(dialog.getByRole("button", { name: "Add it at the end" }))
  expect(text).toHaveValue("The plumber's number is 111\nThe plumber's number is 222")
  await user.click(dialog.getByRole("button", { name: "Use the new text" }))
  await user.click(save)

  await waitFor(() => expect(path()).toBe("/workspaces/w1/notes/1"))
  expect(updated).toMatchObject({ text: "The plumber's number is 222", context: "Pipes" })
  await user.click(screen.getByRole("button", { name: "Back" }))
  expect(await screen.findByRole("link", { name: "New note" })).toBeVisible()
})
