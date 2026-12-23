import { clear, createStore, get, update } from "idb-keyval"

import type { ErrorCode } from "@/api/errors"
import type { Note, Place } from "@/api/types"
import type { Fields } from "@/notes/fields"
import type { NewPlace } from "@/places/requests"

/** A new note or item that Tesseract doesn't have yet, or a change to one. */
export interface UnsentNote {
  id: string
  workspaceId: string
  /** What the change is based on. Missing if the note is new. */
  original?: Note
  fields: Fields
  savedAt: string
  /** Why it couldn't be sent. `changed` if the same thing was changed somewhere else too. */
  problem?: ErrorCode | "changed"
}

export interface UnsentPlace extends NewPlace {
  workspaceId: string
}

/** Both in the order in which they have to be sent. */
export interface Unsent {
  notes: UnsentNote[]
  places: UnsentPlace[]
}

const KEY = "unsent"
const store = createStore("unsent", "unsent")
const NOTHING: Unsent = { notes: [], places: [] }

export const readUnsent = async () => (await get<Unsent>(KEY, store)) ?? NOTHING
export const findUnsentNote = async (id: string) =>
  (await readUnsent()).notes.find((note) => note.id === id)

const change = (changed: (unsent: Unsent) => Unsent) =>
  update<Unsent>(KEY, (unsent = NOTHING) => changed(unsent), store)

/** Replaces what was kept of the same note. */
export const keepNote = (note: UnsentNote) =>
  change(({ notes, places }) => ({ places, notes: [...without(notes, note.id), note] }))

/** Does nothing if the person has saved the note again in the meantime. */
export const markProblem = ({ id, savedAt }: UnsentNote, problem: Partial<UnsentNote>) =>
  change(({ notes, places }) => ({
    places,
    notes: notes.map((note) =>
      note.id === id && note.savedAt === savedAt ? { ...note, ...problem } : note,
    ),
  }))

/** If the person has saved the note again in the meantime, that is now a change to it. */
export const markSent = ({ id, savedAt }: UnsentNote, sent: Note) =>
  change(({ notes, places }) => ({
    places,
    notes: notes.flatMap((note) => {
      if (note.id !== id) return [note]
      return note.savedAt === savedAt ? [] : [{ ...note, original: sent }]
    }),
  }))

export const forgetNote = (id: string) =>
  change(({ notes, places }) => ({ places, notes: without(notes, id) }))

export const keepPlace = (place: UnsentPlace) =>
  change(({ notes, places }) => ({ notes, places: [...without(places, place.id), place] }))

export const forgetPlace = (id: string) =>
  change(({ notes, places }) => ({ notes, places: without(places, id) }))

/** For when the place was added somewhere else first. */
export const replacePlace = (id: string, { id: newId }: Place) =>
  change(({ notes, places }) => ({
    places: without(places, id).map((place) =>
      place.parentId === id ? { ...place, parentId: newId } : place,
    ),
    notes: notes.map((note) => {
      const stock = note.fields.stock.map((line) =>
        line.place_id === id ? { ...line, place_id: newId } : line,
      )
      return { ...note, fields: { ...note.fields, stock } }
    }),
  }))

const without = <Item extends { id: string }>(items: Item[], id: string) =>
  items.filter((item) => item.id !== id)

export const forgetUnsent = () => clear(store)

/** What the note will be like once it is sent. */
export const noteOf = ({ id, workspaceId, original, fields, savedAt }: UnsentNote): Note => ({
  id,
  workspace_id: workspaceId,
  text: fields.text,
  context: fields.context || null,
  stock: fields.stock,
  photo_ids: fields.photoIds,
  created_at: original?.created_at ?? savedAt,
  updated_at: savedAt,
})
