import type { PastStock, Place, Stock } from "@/api/types"

const SEPARATOR = " › "

/** From the outermost place to this one. */
export function pathOf(places: Place[], id: string | null | undefined): Place[] {
  const place = places.find((place) => place.id === id)
  return place ? [...pathOf(places, place.parent_id), place] : []
}

export function describePath(places: Place[], id: string | null | undefined): string {
  return pathOf(places, id)
    .map(({ name }) => name)
    .join(SEPARATOR)
}

/** What is directly inside a place, or the outermost places. */
export function placesIn(places: Place[], id: string | null): Place[] {
  return places.filter((place) => (place.parent_id ?? null) === id)
}

/** Such as "3 in House › Cellar". */
export const describeStock = (places: Place[], { count, place_id }: Stock) =>
  describeCount(count, describePath(places, place_id))

/** With the names that the places had then. */
export const describePastStock = ({ count, place }: PastStock) =>
  describeCount(count, place?.join(SEPARATOR))

function describeCount(count: number, place?: string): string {
  if (!place) return `${count}, place unknown`
  return `${count === 0 ? "None left" : count.toLocaleString()} in ${place}`
}
