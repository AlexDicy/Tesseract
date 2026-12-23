<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"

import AppPage from "@/components/AppPage.vue"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"
import { useWorkspace } from "@/workspaces/current-workspace"

import { type Fields, useDraft, useDraftFields } from "./drafts"
import NoteForm from "./NoteForm.vue"
import { useCreateNote } from "./queries"

const EMPTY: Fields = { text: "", context: "", stock: [], photoIds: [] }

const workspace = useWorkspace()
const draft = useDraft(workspace.value.id, "new")
const fields = useDraftFields(
  draft,
  () => EMPTY,
  () => ({ id: uuidv7() }),
)
const create = useCreateNote(workspace.value.id, draft)
const goBack = useGoBack()

function save() {
  if (draft.value) create.mutate({ id: draft.value.id, ...fields.value }, { onSuccess: goBack })
}
</script>

<template>
  <AppPage title="New note">
    <NoteForm
      v-model="fields"
      :workspace-id="workspace.id"
      start-typing
      :pending="create.isPending.value"
      @save="save"
    >
      <MutationStatus :mutation="create" />
    </NoteForm>
  </AppPage>
</template>
