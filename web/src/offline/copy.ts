import { clear, createStore, get, set, update } from "idb-keyval"

import { api, dataOf } from "@/api/client"
import { isTemporary } from "@/api/errors"
import type { Note, Place, Workspace } from "@/api/types"
import { readPlaces } from "@/places/requests"

import { noteOf, readUnsent, type Unsent } from "./unsent"

/** Everything the person can see, for when there is no connection. */
export interface Copy {
  workspaces: Workspace[]
  /** By the id of their workspace. */
  places: Record<string, Place[]>
  notes: Note[]
  /** When Tesseract was last asked. */
  updatedAt: string
}

const KEY = "copy"
const store = createStore("copy", "copy")
/** The server's limit for one request. */
const MAX_NOTES = 100

/** Changes when the person signs out, so that a download in progress is not stored after that. */
let session = 0

/** With what was not sent yet. */
export async function readCopy(): Promise<Copy | undefined> {
  const [copy, unsent] = await Promise.all([get<Copy>(KEY, store), readUnsent()])
  return copy && withUnsent(copy, unsent)
}

function withUnsent(copy: Copy, unsent: Unsent): Copy {
  const changed = new Set(unsent.notes.map(({ id }) => id))
  const places = { ...copy.places }
  for (const { id, workspaceId, name, parentId, location } of unsent.places) {
    const place = { id, name, parent_id: parentId, has_location: location !== null }
    places[workspaceId] = [...(places[workspaceId] ?? []), place].sort((a, b) =>
      a.name.localeCompare(b.name),
    )
  }
  return {
    ...copy,
    places,
    notes: [...copy.notes.filter(({ id }) => !changed.has(id)), ...unsent.notes.map(noteOf)],
  }
}

/** Only downloads the notes that are new or were changed. */
export async function refreshCopy(): Promise<Note[]> {
  const startedIn = session
  const updatedAt = new Date().toISOString()
  const [workspaces, changes, copy] = await Promise.all([
    dataOf(api.GET("/api/workspaces")),
    dataOf(api.GET("/api/records")),
    get<Copy>(KEY, store),
  ])
  const places = await Promise.all(
    workspaces.map(async ({ id }) => [id, await readPlaces(id)] as const),
  )
  const notes = new Map(copy?.notes.map((note) => [note.id, note]))
  const missing = changes.filter(({ id, workspace_id, updated_at }) => {
    const note = notes.get(id)
    return note?.updated_at !== updated_at || note.workspace_id !== workspace_id
  })
  const save = () =>
    startedIn === session &&
    set(
      KEY,
      {
        workspaces,
        places: Object.fromEntries(places),
        notes: changes.flatMap(({ id }) => notes.get(id) ?? []),
        updatedAt,
      } satisfies Copy,
      store,
    )

  try {
    for (let start = 0; start < missing.length; start += MAX_NOTES) {
      const ids = missing.slice(start, start + MAX_NOTES).map(({ id }) => id)
      const { records } = await dataOf(api.POST("/api/records", { body: { ids } }))
      for (const note of records) notes.set(note.id, note)
    }
  } catch (error) {
    // The next time only has to download the rest.
    if (isTemporary(error)) await save()
    throw error
  }
  await save()
  return [...notes.values()]
}

/** So that a note doesn't disappear if the connection is lost right after sending it. */
export const putInCopy = (note: Note) =>
  update<Copy | undefined>(
    KEY,
    (copy) => copy && { ...copy, notes: [...copy.notes.filter(({ id }) => id !== note.id), note] },
    store,
  )

export async function forgetCopy() {
  session++
  await clear(store)
}
