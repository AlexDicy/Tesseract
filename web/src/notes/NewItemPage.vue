<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"

import AppPage from "@/components/AppPage.vue"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"
import { useSuggestedPlace } from "@/places/suggestion"
import { useWorkspace } from "@/workspaces/current-workspace"

import { useDraft, useDraftFields } from "./drafts"
import NoteForm from "./NoteForm.vue"
import { useCreateNote } from "./queries"

const workspace = useWorkspace()
const draft = useDraft(workspace.value.id, "new-item")
const suggestedPlace = useSuggestedPlace(workspace.value.id)
const fields = useDraftFields(
  draft,
  () => ({
    text: "",
    context: "",
    stock: [{ count: 1, place_id: suggestedPlace.value ?? null }],
    photoIds: [],
  }),
  () => ({ id: uuidv7() }),
)
const create = useCreateNote(workspace.value.id, draft)
const goBack = useGoBack()

function save() {
  if (draft.value) create.mutate({ id: draft.value.id, ...fields.value }, { onSuccess: goBack })
}
</script>

<template>
  <AppPage title="New item">
    <NoteForm
      v-model="fields"
      :workspace-id="workspace.id"
      :pending="create.isPending.value"
      @recognize="suggestedPlace = $event"
      @save="save"
    >
      <MutationStatus :mutation="create" />
    </NoteForm>
  </AppPage>
</template>
