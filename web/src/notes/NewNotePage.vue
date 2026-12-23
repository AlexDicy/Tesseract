<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"

import AppPage from "@/components/AppPage.vue"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"
import { useWorkspace } from "@/workspaces/current-workspace"

import { useDraft, useDraftFields } from "./drafts"
import NoteForm from "./NoteForm.vue"
import { useCreateNote } from "./queries"

const workspace = useWorkspace()
const draft = useDraft(workspace.value.id)
const { text, context } = useDraftFields(draft, () => ({ id: uuidv7(), text: "", context: "" }))
const create = useCreateNote(workspace.value.id, draft)
const goBack = useGoBack()

function save() {
  if (draft.value) create.mutate(draft.value, { onSuccess: goBack })
}
</script>

<template>
  <AppPage title="New note">
    <NoteForm
      v-model:text="text"
      v-model:context="context"
      start-typing
      :pending="create.isPending.value"
      @save="save"
    >
      <MutationStatus :mutation="create" />
    </NoteForm>
  </AppPage>
</template>
