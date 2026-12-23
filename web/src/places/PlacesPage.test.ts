import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { beforeEach, expect, test, vi } from "vitest"

import type { Place } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, failure, note, PERSONAL, server, SHED } from "@/testing/server"

const PLACES: Place[] = [
  { id: "house", name: "House", parent_id: null, has_location: false },
  { id: "cellar", name: "Cellar", parent_id: "house", has_location: false },
  { id: "shelf", name: "Shelf", parent_id: "cellar", has_location: false },
  { id: "shed", name: "Shed", parent_id: null, has_location: false },
]

beforeEach(() => {
  server.use(
    http.get("/api/workspaces/:workspace/places", () => HttpResponse.json(PLACES)),
    http.get("/api/workspaces/:workspace/item-counts", () =>
      HttpResponse.json([{ place_id: "house", items: 1 }]),
    ),
    http.get("/api/workspaces/:workspace/records", ({ request }) => {
      const isHere = new URL(request.url).searchParams.get("place_id") === "cellar"
      const jam = { ...note("1", "Jam"), stock: [{ count: 3, place_id: "shelf" }] }
      return HttpResponse.json({ records: isHere ? [jam] : [] })
    }),
  )
})

test("shows what is in a place and in the places inside it", async () => {
  const { user, path } = await openPage("/places")
  expect(await screen.findByRole("link", { name: /Shed.*No items/ })).toBeVisible()
  await user.click(screen.getByRole("link", { name: /House.*1 item/ }))
  await user.click(await screen.findByRole("link", { name: /Cellar/ }))
  expect(path()).toBe("/workspaces/w1/places/cellar")
  expect(await screen.findByRole("link", { name: /Jam/ })).toHaveTextContent("3 in Shelf")
  await user.click(screen.getByRole("link", { name: "House" }))
  expect(path()).toBe("/workspaces/w1/places/house")
})

test("saves a new item in the place, also in another workspace", async () => {
  const stock = [{ count: 1, place_id: "cellar" }]
  let saved: unknown
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, SHED])),
    http.post("/api/workspaces/w3/records", async ({ request }) => {
      saved = await request.json()
      return HttpResponse.json({ ...note("2", "Drill"), stock })
    }),
  )
  const { user } = await openPage("/workspaces/w3/places/cellar")
  await user.click(await screen.findByRole("link", { name: "New item here" }))
  expect(await screen.findByRole("button", { name: "House › Cellar" })).toBeVisible()
  await user.type(screen.getByLabelText("Name"), "Drill")
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(saved).toMatchObject({ text: "Drill", stock }))
})

test("finds the workspace of a place", async () => {
  server.use(
    http.get("/api/places/cellar", () => HttpResponse.json({ ...PLACES[1], workspace_id: "w3" })),
    http.get("/api/places/gone", () => failure("not_found", 404)),
  )
  const { path } = await openPage("/places/cellar")
  await waitFor(() => expect(path()).toBe("/workspaces/w3/places/cellar"))
  await openPage("/places/gone")
  expect(await screen.findByText(/This place was removed/)).toBeVisible()
})

test("moves a place, but never into itself", async () => {
  let moved: unknown
  server.use(
    http.put("/api/workspaces/w1/places/cellar", async ({ request }) => {
      moved = await request.json()
      return HttpResponse.json(PLACES[1])
    }),
  )
  const user = await edit("cellar")
  const inside = screen.getByLabelText("Inside")
  const options = within(inside).getAllByRole("option")
  expect(options.map((option) => option.textContent?.trim())).toEqual([
    "Nothing else",
    "House",
    "Shed",
  ])
  await user.selectOptions(inside, "Shed")
  await user.click(screen.getByRole("button", { name: "Save" }))
  await waitFor(() => expect(moved).toEqual({ name: "Cellar", parent_id: "shed" }))
})

test("says why a place can't be removed", async () => {
  server.use(http.delete("/api/workspaces/w1/places/cellar", () => failure("place_not_empty", 409)))
  const user = await edit("cellar")
  await user.click(screen.getByRole("button", { name: "Remove" }))
  const question = screen.getByRole("dialog", { name: "Remove Cellar?" })
  await user.click(within(question).getByRole("button", { name: "Remove" }))
  expect(await screen.findByRole("alert")).toHaveTextContent("still things in this place")
})

test("asks before it replaces the location", async () => {
  const replaced = vi.fn()
  const house = { ...PLACES[0]!, has_location: true }
  server.use(
    http.get("/api/workspaces/:workspace/places", () => HttpResponse.json([house])),
    http.put("/api/workspaces/w1/places/house/location", async ({ request }) => {
      replaced(await request.json())
      return HttpResponse.json(house)
    }),
  )
  const coords = { latitude: 10, longitude: 20, accuracy: 5 }
  const getCurrentPosition = (found: (position: unknown) => void) => found({ coords })
  vi.stubGlobal("navigator", Object.assign(navigator, { geolocation: { getCurrentPosition } }))
  const user = await edit("house")
  await user.click(screen.getByRole("button", { name: "Update: I'm there now" }))
  const question = screen.getByRole("dialog", { name: /Replace the saved location of House/ })
  expect(replaced).not.toHaveBeenCalled()
  await user.click(within(question).getByRole("button", { name: "Replace location" }))
  await waitFor(() => expect(replaced).toHaveBeenCalledWith({ latitude: 10, longitude: 20 }))
})

test("readers can only look", async () => {
  server.use(http.get("/api/workspaces", () => HttpResponse.json([FAMILY])))
  const { user } = await openPage("/workspaces/w2/places/cellar")
  expect(await screen.findByRole("link", { name: /Jam/ })).toBeVisible()
  expect(screen.queryByRole("link", { name: "New item here" })).not.toBeInTheDocument()
  await user.click(screen.getByRole("button", { name: "More actions" }))
  expect(screen.queryByRole("button", { name: "Edit place…" })).not.toBeInTheDocument()
})

async function edit(placeId: string) {
  const { user } = await openPage(`/workspaces/w1/places/${placeId}`)
  await user.click(await screen.findByRole("button", { name: "More actions" }))
  await user.click(screen.getByRole("button", { name: "Edit place…" }))
  return user
}
