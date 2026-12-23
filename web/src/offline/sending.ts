import { ApiError, type ErrorCode, hasCode, isTemporary } from "@/api/errors"
import type { Note } from "@/api/types"
import { type Fields, fieldsOf, isSame } from "@/notes/fields"
import { createNote, readNote, updateNote } from "@/notes/requests"
import { uploadPhoto } from "@/photos/upload"
import { addPlace, readPlaces } from "@/places/requests"

import { putInCopy } from "./copy"
import {
  findUnsentNote,
  forgetPlace,
  markProblem,
  markSent,
  readUnsent,
  replacePlace,
  type UnsentNote,
  type UnsentPlace,
} from "./unsent"
import { findUnsentPhoto, forgetPhoto } from "./unsent-photos"

/** What browsers call the time to do that. */
export const SEND = "send"

/**
 * Sends everything that was saved without a connection, and returns whether there was anything.
 * Fails if the connection is lost again.
 *
 * Also runs in the service worker, and never twice at the same time.
 */
export async function sendAll(): Promise<boolean> {
  // Browsers have no locks on pages without HTTPS.
  return "locks" in navigator ? navigator.locks.request("send unsent", sendEach) : sendEach()
}

async function sendEach() {
  const { places, notes } = await readUnsent()
  // Reads each one again, because sending a place can change what comes after it.
  for (const { id } of places) {
    const place = (await readUnsent()).places.find((place) => place.id === id)
    if (place) await sendPlace(place)
  }
  for (const { id } of notes) {
    const note = await findUnsentNote(id)
    // The person has to decide about a conflict.
    if (note && note.problem !== "changed") await sendKeptNote(note)
  }
  return places.length + notes.length > 0
}

async function sendPlace(place: UnsentPlace) {
  const { id, workspaceId, name, parentId } = place
  try {
    await addPlace(workspaceId, place)
    await forgetPlace(id)
  } catch (error) {
    if (mayWorkLater(error)) throw error
    const same = (await readPlaces(workspaceId)).find(
      (other) =>
        (other.parent_id ?? null) === parentId && other.name.toLowerCase() === name.toLowerCase(),
    )
    // Without it, the items in it can't be sent, and the person chooses another place for them.
    await (same ? replacePlace(id, same) : forgetPlace(id))
  }
}

async function sendKeptNote(unsent: UnsentNote) {
  try {
    const { original, workspaceId, id } = unsent
    let fields = unsent.fields
    if (original) {
      const current = await readNote(workspaceId, id)
      const merged = merge(fieldsOf(original), fields, fieldsOf(current))
      if (!merged) return await markProblem(unsent, { problem: "changed", original: current })
      fields = merged
    }
    await markSent(unsent, await sendNote({ ...unsent, fields }))
  } catch (error) {
    if (mayWorkLater(error)) throw error
    await markProblem(unsent, { problem: codeOf(error) })
  }
}

/** Replaces what is there. */
export async function sendNote({ id, workspaceId, original, fields }: UnsentNote): Promise<Note> {
  for (const photoId of fields.photoIds) {
    const file = await findUnsentPhoto(photoId)
    if (!file) continue
    await uploadPhoto({ workspaceId, id: photoId, file })
    await forgetPhoto(photoId)
  }
  const note = await (original ? updateNote : createNote)(workspaceId, id, fields)
  await putInCopy(note)
  return note
}

/** Combines two changes, unless both changed the same field in different ways. */
function merge(original: Fields, ours: Fields, theirs: Fields): Fields | undefined {
  const names = Object.keys(original) as (keyof Fields)[]
  const isOurs = (name: keyof Fields) => !isSame(ours[name], original[name])
  const isTheirs = (name: keyof Fields) =>
    !isSame(theirs[name], original[name]) && !isSame(theirs[name], ours[name])
  if (names.some((name) => isOurs(name) && isTheirs(name))) return undefined
  const changed = names.filter(isOurs).map((name) => [name, ours[name]])
  return { ...theirs, ...(Object.fromEntries(changed) as Partial<Fields>) }
}

const mayWorkLater = (error: unknown) => isTemporary(error) || hasCode(error, "not_signed_in")
const codeOf = (error: unknown): ErrorCode => (error instanceof ApiError ? error.code : "internal")
