import type { PastStock, Place, Stock } from "@/api/types"

const SEPARATOR = " › "

/** From the outermost place to this one. */
export function pathOf(places: Place[], id: string | null | undefined): Place[] {
  const place = places.find((place) => place.id === id)
  return place ? [...pathOf(places, place.parent_id), place] : []
}

/** The names on the way to a place, starting inside another one if it is given and on the way. */
export function describePath(
  places: Place[],
  id: string | null | undefined,
  seenFrom?: string,
): string {
  const path = pathOf(places, id)
  const start = path.findIndex((place) => place.id === seenFrom) + 1
  return path
    .slice(start)
    .map(({ name }) => name)
    .join(SEPARATOR)
}

/** What is directly inside a place, or the outermost places. */
export function placesIn(places: Place[], id: string | null): Place[] {
  return places.filter((place) => (place.parent_id ?? null) === id)
}

/** Those with all of the typed words in their path, first the ones whose own name has them. */
export function findPlaces(places: Place[], typed: string): Place[] {
  const words = foldCase(typed).split(/\s+/).filter(Boolean)
  const contains = (text: string) => words.every((word) => foldCase(text).includes(word))
  const found = places.filter(({ id }) => contains(describePath(places, id)))
  const [byName, byPath] = [true, false].map((isByName) =>
    found.filter(({ name }) => contains(name) === isByName),
  )
  return [...byName!, ...byPath!]
}

const foldCase = (text: string) => text.normalize("NFKD").replaceAll(/\p{M}/gu, "").toLowerCase()

/**
 * Each place before what is inside it, for a list that shows the tree. With an id, only that place
 * and what is inside it.
 */
export function withDepths(places: Place[], id?: string): { place: Place; depth: number }[] {
  const inside = (parentId: string | null, depth: number): { place: Place; depth: number }[] =>
    placesIn(places, parentId).flatMap((place) => [
      { place, depth },
      ...inside(place.id, depth + 1),
    ])
  const root = places.find((place) => place.id === id)
  if (id) return root ? [{ place: root, depth: 0 }, ...inside(id, 1)] : []
  return inside(null, 0)
}

/** Such as "3 in House › Cellar", or "3 in Cellar" for someone who is looking at the house. */
export const describeStock = (
  places: Place[],
  { count, place_id }: Stock,
  seenFrom?: string,
): string =>
  place_id && place_id === seenFrom
    ? `${describeAmount(count)} here`
    : describeCount(count, describePath(places, place_id, seenFrom))

/** With the names that the places had then. */
export const describePastStock = ({ count, place }: PastStock) =>
  describeCount(count, place?.join(SEPARATOR))

function describeCount(count: number, place?: string): string {
  if (!place) return `${count}, place unknown`
  return `${describeAmount(count)} in ${place}`
}

const describeAmount = (count: number) => (count === 0 ? "None left" : count.toLocaleString())
