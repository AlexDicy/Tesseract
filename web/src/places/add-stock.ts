import type { Place, Stock } from "@/api/types"

import { pathOf } from "./tree"

interface StockIn {
  stock: Stock[]
  /** All places of the workspace. */
  places: Place[]
}

/**
 * The stock of an item after more of it were added, which may come from another workspace with
 * places of its own.
 *
 * "House" or an unknown place can also mean the only place in it where the item already is. A
 * place in another house is never taken for it.
 */
export function addStock(item: StockIn, added: StockIn): Stock[] {
  return added.stock.reduce((stock, { count, place_id }) => {
    const place = place_id && findSame(item.places, pathOf(added.places, place_id))
    // It exists only in the other workspace, so the person has to choose one here.
    if (place === undefined) return [...stock, { count, place_id: null }]

    const isInside = (line: Stock) =>
      !place || pathOf(item.places, line.place_id).some(({ id }) => id === place)
    const inside = stock.filter(isInside)
    const same =
      inside.find((line) => (line.place_id ?? null) === (place ?? null)) ??
      (inside.length === 1 ? inside[0] : undefined)
    return same
      ? stock.map((line) => (line === same ? { ...line, count: line.count + count } : line))
      : [...stock, { count, place_id: place }]
  }, item.stock)
}

/** The id of the place with the same names, as the server compares them. */
function findSame(places: Place[], path: Place[]): string | undefined {
  const namesOf = (path: Place[]) => path.map(({ name }) => name.toLowerCase()).join("\n")
  return places.find(({ id }) => namesOf(pathOf(places, id)) === namesOf(path))?.id
}
