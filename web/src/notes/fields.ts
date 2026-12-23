import type { Note, Stock } from "@/api/types"

/** What a person can change. */
export interface Fields {
  text: string
  context: string
  /** Empty for a note. */
  stock: Stock[]
  photoIds: string[]
}

export const fieldsOf = (note: Note): Fields => ({
  text: note.text,
  context: note.context ?? "",
  stock: note.stock,
  photoIds: note.photo_ids,
})

/** An empty context is no reason to lose the one that is there. */
export const replaceWith = (note: Fields, added: Fields): Fields => ({
  ...note,
  text: added.text,
  context: added.context || note.context,
})

export const addTo = (note: Fields, added: Fields): Fields => ({
  ...note,
  text: joinLines(note.text, added.text),
  context: joinLines(note.context, added.context),
})

const joinLines = (...parts: string[]) => parts.filter(Boolean).join("\n")

/** Whether a note was saved with these fields. The server removes spaces around the text. */
export function isSaved(note: Note, fields?: Partial<Fields>): boolean {
  const saved = fieldsOf(note)
  const { text, context, stock, photoIds } = { ...saved, ...fields }
  return (
    saved.text === text.trim() &&
    saved.context === context.trim() &&
    isSame(saved.stock, stock) &&
    isSame(saved.photoIds, photoIds)
  )
}

/** Ignores the order of properties, and whether an empty one is there. */
export function isSame(a: unknown, b: unknown): boolean {
  const normalize = (value: unknown) =>
    JSON.stringify(value, (_, part: unknown) =>
      part && typeof part === "object" && !Array.isArray(part)
        ? Object.entries(part)
            .filter(([, value]) => value != null)
            .sort()
        : part,
    )
  return normalize(a) === normalize(b)
}
