import { File as NodeFile } from "node:buffer"

import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { afterEach, expect, test, vi } from "vitest"

import type { Note, Place } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, failure, note, PERSONAL, server } from "@/testing/server"

const WORKSPACE = "/api/workspaces/w1"
const HOUSE: Place = { id: "house", name: "House", parent_id: null, has_location: true }
const CELLAR: Place = { id: "cellar", name: "Cellar", parent_id: "house", has_location: false }

afterEach(() => vi.unstubAllGlobals())

function answerPlaces(places: Place[]) {
  server.use(http.get(`${WORKSPACE}/places`, () => HttpResponse.json(places)))
}

/** Returns the item once it is saved. */
function receiveItem() {
  const received: Partial<Note>[] = []
  server.use(
    http.post(`${WORKSPACE}/records`, async ({ request }) => {
      const item = (await request.json()) as Note
      received.push(item)
      return HttpResponse.json({ ...note("1", item.text), ...item })
    }),
  )
  return received
}

function answerLocation(accuracy: number) {
  const coords = { latitude: 10, longitude: 20, accuracy }
  const getCurrentPosition = vi.fn((found: PositionCallback) =>
    found({ coords } as GeolocationPosition),
  )
  vi.stubGlobal("navigator", Object.assign(navigator, { geolocation: { getCurrentPosition } }))
  return getCurrentPosition
}

test("saves an item with its count, in a new place inside another", async () => {
  const places = [{ ...HOUSE, has_location: false }]
  answerPlaces(places)
  server.use(
    http.post(`${WORKSPACE}/places`, async ({ request }) => {
      const place = { ...((await request.json()) as Place), has_location: false }
      places.push(place)
      return HttpResponse.json(place)
    }),
  )
  const received = receiveItem()
  const { user, path } = await openPage("/items/new")

  await user.type(await screen.findByLabelText("Name"), "Claw hammer")
  await user.click(screen.getByRole("button", { name: "One more" }))
  await user.click(screen.getByRole("button", { name: "One more" }))
  await user.click(screen.getByRole("button", { name: "Choose a place" }))
  const dialog = within(screen.getByRole("dialog", { name: "Choose a place" }))
  await user.click(await dialog.findByRole("button", { name: "House" }))
  await user.type(dialog.getByLabelText("New place in House"), "Storage room")
  await user.click(dialog.getByRole("button", { name: "Add" }))
  await user.click(await dialog.findByRole("button", { name: "Choose Storage room" }))
  expect(screen.getByRole("button", { name: "House › Storage room" })).toBeVisible()
  await user.click(screen.getByRole("button", { name: "Save" }))

  await waitFor(() => expect(path()).toBe("/"))
  expect(received).toMatchObject([
    { text: "Claw hammer", stock: [{ count: 3, place_id: places[1]!.id }] },
  ])
})

test("finds a place by its name, and offers it for the next item", async () => {
  const shelf = { ...CELLAR, id: "shelf", name: "Étagère", parent_id: "cellar" }
  answerPlaces([{ ...HOUSE, has_location: false }, CELLAR, shelf])
  const received = receiveItem()
  const { user } = await openPage("/items/new")
  await user.type(await screen.findByLabelText("Name"), "Jam")
  await user.click(screen.getByRole("button", { name: "Choose a place" }))
  await user.type(await screen.findByLabelText("Find a place"), "house etag")
  await user.click(screen.getByRole("button", { name: "House › Cellar › Étagère" }))
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(received).toMatchObject([{ stock: [{ place_id: "shelf" }] }]))

  await user.click(await screen.findByRole("link", { name: "New item" }))
  await user.click(await screen.findByRole("button", { name: "Choose a place" }))
  const last = within(await screen.findByRole("list", { name: "Chosen last" }))
  await user.click(last.getByRole("button", { name: "House › Cellar › Étagère" }))
  expect(screen.queryByRole("button", { name: "Choose a place" })).not.toBeInTheDocument()
})

test("suggests the place where the person is", async () => {
  answerPlaces([HOUSE, CELLAR])
  answerLocation(20)
  server.use(
    http.post(`${WORKSPACE}/place-at-location`, () => HttpResponse.json({ place_id: "house" })),
  )
  const received = receiveItem()
  const { user } = await openPage("/items/new")

  expect(await screen.findByRole("button", { name: "House" })).toBeVisible()
  await user.type(screen.getByLabelText("Name"), "Jam")
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(received).toHaveLength(1))
  expect(received[0]!.stock).toEqual([{ count: 1, place_id: "house" }])
})

test("asks for the location only if a place can be recognized, and ignores a vague one", async () => {
  const places = [{ ...HOUSE, has_location: false }]
  answerPlaces(places)
  const locate = answerLocation(20_000)
  const { user } = await openPage("/items/new")
  await user.type(await screen.findByLabelText("Name"), "Jam")
  expect(locate).not.toHaveBeenCalled()

  answerPlaces([HOUSE])
  await openPage("/items/new")
  // A request for the place at this location would fail the test.
  await waitFor(() => expect(locate).toHaveBeenCalled())
  expect(screen.getAllByRole("button", { name: "Choose a place" }).at(-1)).toBeVisible()
})

test("adds to an item that the person already has instead of saving another", async () => {
  answerPlaces([HOUSE, CELLAR])
  const hammer = { ...note("1", "Claw hammer"), stock: [{ count: 2, place_id: "cellar" }] }
  const theirs = { ...note("2", "Mallet"), workspace_id: "w2", stock: [{ count: 1 }] }
  const names: unknown[] = []
  const changes: unknown[] = []
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY])),
    http.post("/api/similar-items", async ({ request }) => {
      names.push(((await request.json()) as { name: string }).name)
      return HttpResponse.json({ records: [hammer, theirs] })
    }),
    http.get(`${WORKSPACE}/records/1`, () => HttpResponse.json(hammer)),
    http.put(`${WORKSPACE}/records/1`, async ({ request }) => {
      const change = (await request.json()) as Partial<Note>
      changes.push(change)
      return HttpResponse.json({ ...hammer, ...change })
    }),
  )
  const { user, path } = await openPage("/items/new")

  await user.type(await screen.findByLabelText("Name"), "Hammer")
  const similar = await screen.findByRole("region", { name: "Closest things you own" })
  expect(within(similar).getByRole("listitem")).toHaveTextContent("Claw hammer")
  await user.click(within(similar).getByRole("button", { name: "Show 1 more" }))
  const [first, second] = within(similar).getAllByRole("listitem")
  expect(await within(first!).findByText("2 in House › Cellar")).toBeVisible()
  // Readers cannot change it.
  expect(within(second!).getByText("Family")).toBeVisible()
  expect(within(second!).queryByRole("button")).not.toBeInTheDocument()
  expect(names).toEqual(["Hammer"])

  await user.click(within(first!).getByRole("button", { name: "Increase count" }))
  const dialog = within(screen.getByRole("dialog", { name: "Increase count of Claw hammer" }))
  expect(await dialog.findByLabelText("How many")).toHaveValue(3)
  await user.click(dialog.getByRole("button", { name: "Save" }))

  await waitFor(() => expect(path()).toBe("/workspaces/w1/notes/1"))
  expect(changes).toMatchObject([
    { text: "Claw hammer", stock: [{ count: 3, place_id: "cellar" }] },
  ])
  await user.click(screen.getByRole("button", { name: "Back" }))
  expect(await screen.findByRole("link", { name: "New item" })).toBeVisible()
})

test("continues an upload after the connection was lost", async () => {
  answerPlaces([{ ...HOUSE, has_location: false }])
  // jsdom's own files cannot be sent.
  const photo = new NodeFile([new Uint8Array(1_200_000)], "hammer.jpg", { type: "image/jpeg" })
  const offsets: number[] = []
  let received = 0
  server.use(
    http.post(`${WORKSPACE}/photos`, () => HttpResponse.json({ received })),
    http.put(`${WORKSPACE}/photos/:id/content`, async ({ request }) => {
      const offset = Number(new URL(request.url).searchParams.get("offset"))
      offsets.push(offset)
      if (offsets.length === 2) return HttpResponse.error()
      received = offset + (await request.arrayBuffer()).byteLength
      return HttpResponse.json({ received })
    }),
    http.post(`${WORKSPACE}/photos/:id/finish`, () => HttpResponse.json({ place_id: "house" })),
  )
  const items = receiveItem()
  const { user } = await openPage("/items/new")

  await user.type(await screen.findByLabelText("Name"), "Claw hammer")
  await user.upload(screen.getByLabelText("Choose photos"), photo as unknown as File)
  expect(await screen.findByRole("button", { name: "Show the photo" })).toBeVisible()
  expect(received).toBe(photo.size)
  expect(offsets).toEqual([0, 524_288, 524_288, 1_048_576])

  // The photo says where it was taken.
  expect(await screen.findByRole("button", { name: "House" })).toBeVisible()
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(items).toHaveLength(1))
  expect(items[0]!.photo_ids).toHaveLength(1)
})

test("does not save while a photo is missing", async () => {
  server.use(http.post(`${WORKSPACE}/photos`, () => failure("internal", 500)))
  const { user } = await openPage("/items/new")
  await user.type(await screen.findByLabelText("Name"), "Claw hammer")
  await user.upload(
    screen.getByLabelText("Choose photos"),
    new File(["photo"], "hammer.jpg", { type: "image/jpeg" }),
  )
  expect(await screen.findByRole("button", { name: "Try again" })).toBeVisible()
  expect(screen.getByRole("button", { name: "Uploading photos…" })).toBeDisabled()

  await user.click(screen.getByRole("button", { name: "Cancel" }))
  expect(screen.getByRole("button", { name: "Save" })).toBeEnabled()
})
