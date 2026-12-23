import { useLocalStorage } from "@vueuse/core"
import { computed, type Ref } from "vue"

import type { Note, Stock } from "@/api/types"

/** What a person can change. */
export interface Fields {
  text: string
  context: string
  /** Empty for a note. */
  stock: Stock[]
  photoIds: string[]
}

export interface Draft {
  id: string
  /** Only the changed ones. */
  fields?: Partial<Fields>
  /** For a change to a note: when the note was last changed before this change began. */
  basedOn?: string
}

/** What was typed but not saved yet. It survives a lost connection and a closed page. */
const drafts = useLocalStorage<Record<string, Draft>>("drafts", {})

/** What is new has one draft for each kind, and an item also one for each place it is added to. */
export type NewDraft = "new" | "new-item" | `new-item/${string}`

/** The id is that of a note, or a `NewDraft`. */
export function useDraft(workspaceId: string, noteId: string): Ref<Draft | undefined> {
  const key = `${workspaceId}/${noteId}`
  return computed({
    get: () => drafts.value[key],
    set(draft) {
      if (draft) drafts.value[key] = draft
      else delete drafts.value[key]
    },
  })
}

export function forgetDrafts() {
  drafts.value = {}
}

/**
 * The fields of a note, as in the draft if there is one. Typing changes the draft, and undoing
 * everything removes it.
 */
export function useDraftFields(
  draft: Ref<Draft | undefined>,
  original: () => Fields,
  start: () => Draft,
) {
  return computed<Fields>({
    get: () => ({ ...original(), ...draft.value?.fields }),
    set(fields) {
      const saved = original()
      const names = Object.keys(saved) as (keyof Fields)[]
      const changed = names.filter((name) => !isSame(fields[name], saved[name]))
      draft.value =
        changed.length > 0
          ? {
              ...(draft.value ?? start()),
              fields: Object.fromEntries(changed.map((name) => [name, fields[name]])),
            }
          : undefined
    },
  })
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
function isSame(a: unknown, b: unknown): boolean {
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
