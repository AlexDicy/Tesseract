import type { Place, Stock } from "@/api/types"

/** From the outermost place to this one. */
export function pathOf(places: Place[], id: string | null | undefined): Place[] {
  const place = places.find((place) => place.id === id)
  return place ? [...pathOf(places, place.parent_id), place] : []
}

export function describePath(places: Place[], id: string | null | undefined): string {
  return pathOf(places, id)
    .map(({ name }) => name)
    .join(" › ")
}

/** What is directly inside a place, or the outermost places. */
export function placesIn(places: Place[], id: string | null): Place[] {
  return places.filter((place) => (place.parent_id ?? null) === id)
}

/** Such as "3 in House › Cellar". */
export function describeStock(places: Place[], { count, place_id }: Stock): string {
  if (!place_id) return `${count}, place unknown`
  const amount = count === 0 ? "None left" : count.toLocaleString()
  return `${amount} in ${describePath(places, place_id)}`
}
