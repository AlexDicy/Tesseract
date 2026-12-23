<script setup lang="ts">
import { ref } from "vue"

import type { Note } from "@/api/types"
import AppPage from "@/components/AppPage.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import { useSuggestedPlace } from "@/places/suggestion"
import type { Shared } from "@/sharing/inbox"
import { photosFor } from "@/sharing/queries"
import { useWorkspace } from "@/workspaces/current-workspace"
import WorkspaceSwitcher from "@/workspaces/WorkspaceSwitcher.vue"

import IncreaseCountDialog from "./IncreaseCountDialog.vue"
import { useNewNote } from "./new-note"
import NoteForm from "./NoteForm.vue"
import SimilarItems from "./SimilarItems.vue"

const {
  workspaceId = useWorkspace().value.id,
  placeId = undefined,
  shared = undefined,
} = defineProps<{
  /** The current one if left out. */
  workspaceId?: string
  /** Where the item is. Otherwise, a place is suggested. */
  placeId?: string
  shared?: Shared
}>()

const suggestedPlace = placeId ? ref<string>() : useSuggestedPlace(workspaceId)
const { fields, create, save, showInstead, discard, takeWordsTo } = useNewNote(
  workspaceId,
  placeId ? `new-item/${placeId}` : "new-item",
  () => ({
    text: "",
    context: "",
    stock: [{ count: 1, place_id: placeId ?? suggestedPlace.value ?? null }],
    photoIds: [],
  }),
  shared,
)
/** What the person already has, so nothing new is saved. */
const existing = ref<Note>()
</script>

<template>
  <AppPage title="New item">
    <template v-if="shared" #actions>
      <WorkspaceSwitcher only-editable @switch="takeWordsTo" />
    </template>
    <NoteForm
      v-model="fields"
      :workspace-id="workspaceId"
      :new-photos="photosFor(workspaceId, shared)"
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
      <template v-if="shared" #actions>
        <ConfirmButton label="Discard" question="Discard what you shared?" @confirm="discard" />
      </template>
    </NoteForm>
    <!-- Outside the form, which would be saved by pressing Enter in a field. -->
    <IncreaseCountDialog
      v-if="existing"
      :item="existing"
      :new-item="fields"
      :workspace-id="workspaceId"
      @close="existing = undefined"
      @added="showInstead(existing)"
    />
  </AppPage>
</template>
