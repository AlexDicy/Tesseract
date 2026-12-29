import { File as NodeFile } from "node:buffer"

import { cleanup, screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { beforeEach, expect, test } from "vitest"

import type { Note, Place } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { failure, note, server } from "@/testing/server"

import { readCopy } from "./copy"
import { readUnsent } from "./unsent"

const WORKSPACE = "/api/workspaces/w1"
const HOUSE: Place = { id: "house", name: "House", parent_id: null, has_location: false }

/** What the server has. */
let notes: Note[]
let places: Place[]
/** The ids of the notes that a page has downloaded for its copy. */
let downloaded: string[]

beforeEach(() => {
  notes = [
    { ...note("1", "Batteries"), stock: [{ count: 5, place_id: "house" }] },
    note("2", "The spare keys are with the neighbour"),
  ]
  places = [HOUSE]
  downloaded = []
  connect()
})

test("finds and shows everything without a connection", async () => {
  await openAndDisconnect()
  const { user, path } = await openPage("/")
  await user.type(await screen.findByRole("searchbox"), "baterry")
  await user.click(await screen.findByRole("link", { name: /Batteries.*5 in House/ }))
  expect(await screen.findByLabelText("How many")).toHaveValue(5)

  await openPage("/places/house")
  expect(await screen.findByRole("link", { name: /Batteries.*5 here/ })).toBeVisible()
  expect(path()).toBe("/workspaces/w1/notes/1")
})

test("downloads only what has changed", async () => {
  await openPage("/")
  await waitFor(() => expect(downloaded).toEqual(["1", "2"]))
  await waitFor(async () => expect((await readCopy())?.notes).toHaveLength(2))
  cleanup()

  changeNote("2", { text: "The spare keys are in the shed" })
  notes = notes.filter(({ id }) => id !== "1")
  await openPage("/")
  await waitFor(async () => expect((await readCopy())?.notes).toEqual(notes))
  expect(downloaded).toEqual(["1", "2", "2"])
})

test("sends an item with its new place and photo once there is a connection", async () => {
  const { user, path } = await openAndDisconnect()
  await user.click(await screen.findByRole("link", { name: "New item" }))
  await user.type(await screen.findByLabelText("Name"), "Drill")
  // jsdom's own files cannot be sent.
  const photo = new NodeFile(["photo"], "drill.jpg", { type: "image/jpeg" })
  await user.upload(screen.getByLabelText("Choose photos"), photo as unknown as File)
  expect(await screen.findByRole("button", { name: "Show the photo" })).toBeVisible()
  await user.click(screen.getByRole("button", { name: "Choose a place" }))
  const dialog = within(screen.getByRole("dialog", { name: "Choose a place" }))
  await user.type(await dialog.findByLabelText("New place"), "Shed")
  await user.click(dialog.getByRole("button", { name: "Add" }))
  await user.click(await dialog.findByRole("button", { name: "Choose Shed" }))
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(path()).toBe("/"))
  expect(await screen.findByRole("link", { name: /Drill.*1 in Shed.*Not sent yet/ })).toBeVisible()

  // Someone else had the same idea.
  places.push({ ...HOUSE, id: "their shed", name: "Shed" })
  reconnect()
  await waitFor(() => expect(notes).toHaveLength(3))
  expect(notes[2]).toMatchObject({ text: "Drill", stock: [{ count: 1, place_id: "their shed" }] })
  expect(notes[2]!.photo_ids).toHaveLength(1)
  await waitFor(() => expect(screen.queryByText(/Not sent yet/)).not.toBeInTheDocument())
  expect(screen.getByRole("link", { name: /Drill/ })).toBeVisible()
  expect(places).toHaveLength(2)
})

test("combines a change with another one to the same item", async () => {
  const { user } = await openAndDisconnect()
  await user.click(await screen.findByRole("link", { name: /Batteries/ }))
  await user.click(await screen.findByRole("button", { name: "One less" }))
  await user.click(screen.getByRole("button", { name: "Back" }))
  expect(await screen.findByRole("link", { name: /4 in House.*Not sent yet/ })).toBeVisible()

  changeNote("1", { text: "AA batteries" })
  reconnect()
  await waitFor(() =>
    expect(notes[0]).toMatchObject({
      text: "AA batteries",
      stock: [{ count: 4, place_id: "house" }],
    }),
  )
})

test("asks when someone else has changed the same thing", async () => {
  const { user } = await openAndDisconnect()
  await user.click(await screen.findByRole("link", { name: /spare keys/ }))
  await user.click(await screen.findByRole("link", { name: "Edit" }))
  await user.type(await screen.findByLabelText("Note"), " upstairs")
  await user.click(screen.getByRole("button", { name: "Save" }))
  expect(await screen.findByText(/Not sent yet/)).toBeVisible()

  changeNote("2", { text: "The spare keys are in the shed" })
  reconnect()
  const refused = within(await screen.findByRole("region", { name: "Couldn't be sent" }))
  await user.click(refused.getByRole("link", { name: /upstairs/ }))
  expect(await screen.findByLabelText("Note")).toHaveValue(
    "The spare keys are with the neighbour upstairs",
  )
  expect(screen.getByText("The spare keys are in the shed")).toBeVisible()
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(notes[1]!.text).toMatch(/upstairs/))
  expect((await readUnsent()).notes).toEqual([])
})

test("says why something was refused, so that it can be corrected", async () => {
  const { user, path } = await openAndDisconnect()
  await user.click(await screen.findByRole("link", { name: "New note" }))
  await user.type(await screen.findByLabelText("Note"), "My password")
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(path()).toBe("/"))

  reconnect()
  const refused = within(await screen.findByRole("region", { name: "Couldn't be sent" }))
  await user.click(refused.getByRole("link", { name: /where the secret is kept/ }))
  const text = await screen.findByLabelText("Note")
  await user.clear(text)
  await user.type(text, "It is in the safe")
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(notes.at(-1)!.text).toBe("It is in the safe"))
  await waitFor(() =>
    expect(screen.queryByRole("region", { name: "Couldn't be sent" })).not.toBeInTheDocument(),
  )
})

test("deletes the copy when the session has ended, but not what is waiting", async () => {
  const { user, path } = await openAndDisconnect()
  await user.click(await screen.findByRole("link", { name: "New note" }))
  await user.type(await screen.findByLabelText("Note"), "The ladder is in the shed")
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(path()).toBe("/"))

  server.use(http.all("/api/*", () => failure("not_signed_in", 401)))
  window.dispatchEvent(new Event("online"))
  await waitFor(() => expect(path()).toBe("/sign-in"))
  await waitFor(async () => expect(await readCopy()).toBeUndefined())
  expect((await readUnsent()).notes).toHaveLength(1)
})

async function openAndDisconnect() {
  const page = await openPage("/")
  await waitFor(async () => expect((await readCopy())?.notes).toHaveLength(notes.length))
  server.use(http.all("/api/*", () => HttpResponse.error()))
  window.dispatchEvent(new Event("offline"))
  expect(await screen.findByText("Offline mode")).toBeVisible()
  return page
}

function reconnect() {
  server.resetHandlers()
  connect()
  window.dispatchEvent(new Event("online"))
}

function changeNote(id: string, change: Partial<Note>) {
  const updated_at = new Date().toISOString()
  notes = notes.map((note) => (note.id === id ? { ...note, ...change, updated_at } : note))
  return notes.find((note) => note.id === id)
}

function connect() {
  server.use(
    http.get("/api/records", () => HttpResponse.json(notes)),
    http.post("/api/records", async ({ request }) => {
      const { ids } = (await request.json()) as { ids: string[] }
      downloaded.push(...ids)
      return HttpResponse.json({ records: notes.filter(({ id }) => ids.includes(id)) })
    }),
    http.get(`${WORKSPACE}/places`, () => HttpResponse.json(places)),
    http.post(`${WORKSPACE}/places`, async ({ request }) => {
      const place = (await request.json()) as Place
      if (places.some(({ name }) => name === place.name)) return failure("already_exists", 409)
      places.push(place)
      return HttpResponse.json(place)
    }),
    http.get(`${WORKSPACE}/item-counts`, () => HttpResponse.json([])),
    http.get(`${WORKSPACE}/records`, () => HttpResponse.json({ records: notes })),
    http.post(`${WORKSPACE}/records`, async ({ request }) => {
      const change = (await request.json()) as Note
      if (change.text.includes("password")) return failure("contains_secret", 422)
      const saved = { ...note(change.id, change.text), ...change }
      notes.push(saved)
      return HttpResponse.json(saved)
    }),
    http.get(`${WORKSPACE}/records/:id`, ({ params }) =>
      HttpResponse.json(notes.find(({ id }) => id === params.id)),
    ),
    http.put(`${WORKSPACE}/records/:id`, async ({ params, request }) =>
      HttpResponse.json(changeNote(params.id as string, (await request.json()) as Partial<Note>)),
    ),
    http.get(`${WORKSPACE}/records/:id/codes`, () => HttpResponse.json({ codes: [] })),
    http.post(`${WORKSPACE}/photos`, () => HttpResponse.json({ received: 0 })),
    http.put(`${WORKSPACE}/photos/:id/content`, async ({ request }) =>
      HttpResponse.json({ received: (await request.arrayBuffer()).byteLength }),
    ),
    http.post(`${WORKSPACE}/photos/:id/finish`, () => HttpResponse.json({})),
  )
}
