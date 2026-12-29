import { useLocalStorage } from "@vueuse/core"
import { computed, type Ref } from "vue"

import type { Note } from "@/api/types"

import { type Fields, isSame } from "./fields"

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

export const hasDraft = ({ workspace_id, id }: Note) => `${workspace_id}/${id}` in drafts.value

/** Those in all of the drafts. */
export const draftPhotos = () =>
  Object.values(drafts.value).flatMap(({ fields }) => fields?.photoIds ?? [])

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
