import { ApiError } from "@/api/errors"
import type { Note, Place } from "@/api/types"
import { checkPhoto, type Upload, uploadPhoto } from "@/photos/upload"
import { addPlace, type NewPlace } from "@/places/requests"

import { isConnected, isConnectionLost, whileConnected } from "./connection"
import { readCopy } from "./copy"
import { sendNote } from "./sending"
import {
  findUnsentNote,
  forgetNote,
  keepNote,
  keepPlace,
  noteOf,
  readUnsent,
  type UnsentNote,
} from "./unsent"
import { keepPhoto } from "./unsent-photos"

/** Saves a note, or keeps it on this device to send it once there is a connection. */
export async function saveNote(change: Omit<UnsentNote, "savedAt">): Promise<Note> {
  const { text, context } = change.fields
  const earlier = await findUnsentNote(change.id)
  const unsent: UnsentNote = {
    ...change,
    original: earlier ? earlier.original : change.original,
    fields: { ...change.fields, text: text.trim(), context: context.trim() },
    savedAt: new Date().toISOString(),
  }
  const isWaiting = earlier !== undefined && !earlier.problem
  return sendOrKeep(
    !isWaiting && !(await hasUnsentPlaces(change.workspaceId)),
    async () => {
      const note = await sendNote(unsent)
      if (earlier) await forgetNote(note.id)
      return note
    },
    async () => {
      // The browser can't store the objects that Vue has wrapped.
      await keepNote(JSON.parse(JSON.stringify(unsent)) as UnsentNote)
      return noteOf(unsent)
    },
  )
}

/** Adds a place, or keeps it on this device to send it once there is a connection. */
export async function savePlace(workspaceId: string, place: NewPlace): Promise<Place> {
  const name = place.name.trim()
  return sendOrKeep(
    !(await hasUnsentPlaces(workspaceId)),
    () => addPlace(workspaceId, place),
    async () => {
      const others = (await readCopy())?.places[workspaceId] ?? []
      const isTaken = others.some(
        (other) =>
          other.id !== place.id &&
          (other.parent_id ?? null) === place.parentId &&
          other.name.toLowerCase() === name.toLowerCase(),
      )
      if (isTaken) throw new ApiError("already_exists")
      await keepPlace({ ...place, name, workspaceId })
      const { id, parentId, location } = place
      return { id, name, parent_id: parentId, has_location: location !== null }
    },
  )
}

/** Uploads a photo, or keeps it on this device until its item is sent. */
export async function uploadOrKeepPhoto(upload: Upload): Promise<string | undefined> {
  checkPhoto(upload.file)
  return sendOrKeep(
    true,
    () => uploadPhoto(upload),
    async () => {
      await keepPhoto(upload.id, upload.file)
      return undefined
    },
  )
}

/** What depends on something that was not sent yet has to wait for it. */
async function sendOrKeep<Saved>(
  canBeSent: boolean,
  send: () => Promise<Saved>,
  keep: () => Promise<Saved>,
): Promise<Saved> {
  if (canBeSent && isConnected()) {
    try {
      return await whileConnected(send)
    } catch (error) {
      if (!(await isConnectionLost(error))) throw error
    }
  }
  return keep()
}

const hasUnsentPlaces = async (workspaceId: string) =>
  (await readUnsent()).places.some((place) => place.workspaceId === workspaceId)
