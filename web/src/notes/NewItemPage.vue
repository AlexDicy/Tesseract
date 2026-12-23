<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { ref } from "vue"
import { useRouter } from "vue-router"

import type { Note } from "@/api/types"
import AppPage from "@/components/AppPage.vue"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"
import { useSuggestedPlace } from "@/places/suggestion"
import { useWorkspace } from "@/workspaces/current-workspace"

import IncreaseCountDialog from "./IncreaseCountDialog.vue"
import { addressOf } from "./address"
import { useDraft, useDraftFields } from "./drafts"
import NoteForm from "./NoteForm.vue"
import { useCreateNote } from "./queries"
import SimilarItems from "./SimilarItems.vue"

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
const router = useRouter()
/** What the person already has, so nothing new is saved. */
const existing = ref<Note>()

function save() {
  if (draft.value) create.mutate({ id: draft.value.id, ...fields.value }, { onSuccess: goBack })
}

function showExisting(item: Note) {
  draft.value = undefined
  void router.replace(addressOf(item))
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
      <template #similar>
        <SimilarItems
          :name="fields.text"
          :disabled="create.isPending.value"
          @choose="existing = $event"
        />
      </template>
      <MutationStatus :mutation="create" />
    </NoteForm>
    <!-- Outside the form, which would be saved by pressing Enter in a field. -->
    <IncreaseCountDialog
      v-if="existing"
      :item="existing"
      :new-item="fields"
      :workspace-id="workspace.id"
      @close="existing = undefined"
      @added="showExisting(existing)"
    />
  </AppPage>
</template>
