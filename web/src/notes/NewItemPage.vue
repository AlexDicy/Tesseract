<script setup lang="ts">
import { ref } from "vue"
import { useRouter } from "vue-router"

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
import { addressOf } from "./address"
import { useNewNote } from "./new-note"
import NoteForm from "./NoteForm.vue"
import SimilarItems from "./SimilarItems.vue"

const { shared = undefined } = defineProps<{ shared?: Shared }>()

const suggestedPlace = useSuggestedPlace(useWorkspace().value.id)
const { workspaceId, fields, create, save, drop, discard, takeWordsTo } = useNewNote(
  "new-item",
  () => ({
    text: "",
    context: "",
    stock: [{ count: 1, place_id: suggestedPlace.value ?? null }],
    photoIds: [],
  }),
  shared,
)
const router = useRouter()
/** What the person already has, so nothing new is saved. */
const existing = ref<Note>()

function showExisting(item: Note) {
  drop()
  void router.replace(addressOf(item))
}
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
      @added="showExisting(existing)"
    />
  </AppPage>
</template>
