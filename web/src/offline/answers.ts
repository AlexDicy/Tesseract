import type { Note } from "@/api/types"
import { pathOf } from "@/places/tree"

import type { Copy } from "./copy"
import { searchWords } from "./search"

/** The same answers as from the server, but from the copy on this device. */

const PAGE_SIZE = 50
const MAX_RESULTS = 10
const MAX_SIMILAR = 3

const isItem = (note: Note) => note.stock.length > 0
const newestFirst = (a: Note, b: Note) =>
  Date.parse(b.created_at) - Date.parse(a.created_at) || (a.id < b.id ? 1 : -1)

/** The places of an item, with those around them. */
const placesAround = ({ places }: Copy, { workspace_id, stock }: Note) =>
  new Set(
    stock.flatMap(({ place_id }) =>
      pathOf(places[workspace_id] ?? [], place_id).map(({ id }) => id),
    ),
  )

export function recentNotes(copy: Copy, workspaceId: string, placeId?: string, after?: string) {
  const notes = copy.notes
    .filter((note) => note.workspace_id === workspaceId)
    .filter((note) => !placeId || placesAround(copy, note).has(placeId))
    .sort(newestFirst)
  // The server's positions end with the id as well.
  const start = after ? notes.findIndex(({ id }) => after.endsWith(id)) + 1 : 0
  const records = notes.slice(start, start + PAGE_SIZE)
  const hasMore = start + PAGE_SIZE < notes.length
  return { records, next: hasMore ? records.at(-1)!.id : null }
}

export function itemCounts(copy: Copy, workspaceId: string) {
  const counts = new Map<string, number>()
  for (const note of copy.notes) {
    if (note.workspace_id !== workspaceId) continue
    for (const id of placesAround(copy, note)) counts.set(id, (counts.get(id) ?? 0) + 1)
  }
  return [...counts].map(([place_id, items]) => ({ place_id, items }))
}

/** Without a workspace, searches all of them. Whatever has the words is close. */
export function search(copy: Copy, question: string, workspaceId?: string) {
  const notes = copy.notes.filter((note) => !workspaceId || note.workspace_id === workspaceId)
  const records = searchWords(copy, notes, question, { limit: MAX_RESULTS, withPlaces: true })
  return { records, close: records.length }
}

export const similarItems = (copy: Copy, name: string) => ({
  records: searchWords(copy, copy.notes.filter(isItem), name, { limit: MAX_SIMILAR }),
})

export const findNote = (copy: Copy, workspaceId: string, id: string) =>
  copy.notes.find((note) => note.id === id && note.workspace_id === workspaceId)

/** With its workspace. */
export function findPlace(copy: Copy, placeId: string) {
  for (const [workspace_id, places] of Object.entries(copy.places)) {
    const place = places.find(({ id }) => id === placeId)
    if (place) return { ...place, workspace_id }
  }
  return undefined
}
