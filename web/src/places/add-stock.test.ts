import { expect, test } from "vitest"

import type { Place, Stock } from "@/api/types"

import { addStock } from "./add-stock"

const place = (id: string, name: string, parent_id: string | null = null): Place => ({
  id,
  name,
  parent_id,
  has_location: false,
})
const PLACES = [
  place("house", "House"),
  place("cellar", "Cellar", "house"),
  place("garage", "Garage", "house"),
  place("cabin", "Cabin"),
]
const IN_CELLAR = { count: 2, place_id: "cellar" }

const add = (stock: Stock[], place_id: string | null, places = PLACES) =>
  addStock({ stock, places: PLACES }, { stock: [{ count: 1, place_id }], places })

test("raises the count in the same place, or in the only one that can be meant", () => {
  const raised = [{ count: 3, place_id: "cellar" }]
  expect(add([IN_CELLAR], "cellar")).toEqual(raised)
  expect(add([IN_CELLAR], "house")).toEqual(raised)
  expect(add([IN_CELLAR], null)).toEqual(raised)
})

test("adds a place when the item is somewhere else, or in several places", () => {
  const inCabin = { count: 1, place_id: "cabin" }
  const inGarage = { count: 5, place_id: "garage" }
  expect(add([IN_CELLAR], "cabin")).toEqual([IN_CELLAR, inCabin])
  expect(add([IN_CELLAR, inGarage], null)).toEqual([
    IN_CELLAR,
    inGarage,
    { count: 1, place_id: null },
  ])
})

test("finds places of another workspace by their names", () => {
  const theirs = [place("h", "house"), place("c", "cellar", "h"), place("a", "Attic", "h")]
  expect(add([IN_CELLAR], "c", theirs)).toEqual([{ count: 3, place_id: "cellar" }])
  // The item may not be in the only place where it already is.
  expect(add([IN_CELLAR], "a", theirs)).toEqual([IN_CELLAR, { count: 1, place_id: null }])
})
