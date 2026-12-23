import { v7 as uuidv7 } from "uuid"

import { useGoBack } from "@/components/go-back"
import type { Shared } from "@/sharing/inbox"
import { useForgetShared } from "@/sharing/queries"
import { useWorkspace } from "@/workspaces/current-workspace"

import { type Fields, useDraft, useDraftFields } from "./drafts"
import { useCreateNote } from "./queries"

/** The form for a new note or item, which may begin with what someone shared from another app. */
export function useNewNote(kind: "new" | "new-item", empty: () => Fields, shared?: Shared) {
  const workspaceId = useWorkspace().value.id
  const draft = useDraft(workspaceId, shared?.id ?? kind)
  const fields = useDraftFields(
    draft,
    () => ({ ...empty(), ...(shared && { text: shared.text, context: shared.context }) }),
    () => ({ id: shared?.id ?? uuidv7() }),
  )
  const forgetShared = useForgetShared()
  const create = useCreateNote(workspaceId, draft, drop)
  const goBack = useGoBack()

  function save() {
    const id = draft.value?.id ?? shared?.id
    if (id) create.mutate({ id, ...fields.value }, { onSuccess: goBack })
  }

  function drop() {
    draft.value = undefined
    if (shared) void forgetShared(shared.id)
  }

  function discard() {
    drop()
    goBack()
  }

  /** Photos and places belong to one workspace, but the words can come along. */
  function takeWordsTo(otherWorkspaceId: string) {
    if (!draft.value) return
    const { text, context } = fields.value
    useDraft(otherWorkspaceId, draft.value.id).value = {
      id: draft.value.id,
      fields: { text, context },
    }
    draft.value = undefined
  }

  return { workspaceId, fields, create, save, drop, discard, takeWordsTo }
}
