import { screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { beforeEach, expect, test } from "vitest"

import type { Place } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, failure, note, server } from "@/testing/server"

const PLACES: Place[] = [
  { id: "house", name: "House", parent_id: null, has_location: false },
  { id: "cellar", name: "Cellar", parent_id: "house", has_location: false },
  { id: "shelf", name: "Shelf", parent_id: "cellar", has_location: false },
  { id: "shed", name: "Shed", parent_id: null, has_location: false },
]

beforeEach(() => {
  server.use(
    http.get("/api/workspaces/:workspace/places", () => HttpResponse.json(PLACES)),
    http.get("/api/workspaces/:workspace/records", ({ request }) => {
      const isHere = new URL(request.url).searchParams.get("place_id") === "cellar"
      const jam = { ...note("1", "Jam"), stock: [{ count: 3, place_id: "shelf" }] }
      return HttpResponse.json({ records: isHere ? [jam] : [] })
    }),
  )
})

test("shows what is in a place and in the places inside it", async () => {
  const { user, path } = await openPage("/places")
  await user.click(await screen.findByRole("link", { name: "House" }))
  await user.click(await screen.findByRole("link", { name: "Cellar" }))
  expect(path()).toBe("/places/cellar")
  expect(await screen.findByRole("link", { name: /Jam/ })).toHaveTextContent(
    "3 in House › Cellar › Shelf",
  )
})

test("moves a place, but never into itself", async () => {
  let moved: unknown
  server.use(
    http.put("/api/workspaces/w1/places/cellar", async ({ request }) => {
      moved = await request.json()
      return HttpResponse.json(PLACES[1])
    }),
  )
  const { user } = await openPage("/places/cellar")
  const inside = await screen.findByLabelText("Inside")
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
  const { user } = await openPage("/places/cellar")
  await user.click(await screen.findByRole("button", { name: "Remove" }))
  await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Remove" }))
  expect(await screen.findByRole("alert")).toHaveTextContent("still things in this place")
})

test("readers can only look", async () => {
  server.use(http.get("/api/workspaces", () => HttpResponse.json([FAMILY])))
  await openPage("/places/cellar")
  expect(await screen.findByRole("link", { name: /Jam/ })).toBeVisible()
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument()
})
