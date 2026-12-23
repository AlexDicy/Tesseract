import { useLocalStorage } from "@vueuse/core"
import { computed, type Ref } from "vue"

export interface Draft {
  id: string
  text: string
  context: string
  /** For a change to a note: when the note was last changed before this change began. */
  basedOn?: string
}

/** What was typed but not saved yet. It survives a lost connection and a closed page. */
const drafts = useLocalStorage<Record<string, Draft>>("drafts", {})

export function useDraft(workspaceId: string, noteId = "new"): Ref<Draft | undefined> {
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

/** The fields of a note. Typing changes the draft, and undoing everything removes it. */
export function useDraftFields(draft: Ref<Draft | undefined>, original: () => Draft) {
  const field = (name: "text" | "context") =>
    computed({
      get: () => (draft.value ?? original())[name],
      set(value) {
        const saved = original()
        const changed = { ...saved, ...draft.value, [name]: value }
        const isUndone = changed.text === saved.text && changed.context === saved.context
        draft.value = isUndone ? undefined : changed
      },
    })
  return { text: field("text"), context: field("context") }
}
