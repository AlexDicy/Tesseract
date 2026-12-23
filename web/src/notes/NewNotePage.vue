<script setup lang="ts">
import { ref } from "vue"

import type { Note } from "@/api/types"
import AppPage from "@/components/AppPage.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import type { Shared } from "@/sharing/inbox"
import { useWorkspace } from "@/workspaces/current-workspace"
import WorkspaceSwitcher from "@/workspaces/WorkspaceSwitcher.vue"

import { useNewNote } from "./new-note"
import NoteForm from "./NoteForm.vue"
import SimilarNotes from "./SimilarNotes.vue"
import UpdateNoteDialog from "./UpdateNoteDialog.vue"

const { shared = undefined } = defineProps<{ shared?: Shared }>()

const workspaceId = useWorkspace().value.id
const { fields, create, save, showInstead, discard, takeWordsTo } = useNewNote(
  workspaceId,
  "new",
  () => ({ text: "", context: "", stock: [], photoIds: [] }),
  shared,
)
/** The one to update, so nothing new is saved. */
const existing = ref<Note>()
</script>

<template>
  <AppPage title="New note">
    <template v-if="shared" #actions>
      <WorkspaceSwitcher only-editable @switch="takeWordsTo" />
    </template>
    <NoteForm
      v-model="fields"
      :workspace-id="workspaceId"
      :start-typing="!shared"
      :pending="create.isPending.value"
      @save="save"
    >
      <template #similar>
        <SimilarNotes
          :text="fields.text"
          :disabled="create.isPending.value"
          @choose="existing = $event"
        />
      </template>
      <MutationStatus :mutation="create" />
      <template v-if="shared" #actions>
        <ConfirmButton label="Discard" question="Discard what you shared?" @confirm="discard" />
      </template>
    </NoteForm>
    <!-- Outside the form, because it has its own. -->
    <UpdateNoteDialog
      v-if="existing"
      :note="existing"
      :new-note="fields"
      @close="existing = undefined"
      @updated="showInstead(existing)"
    />
  </AppPage>
</template>
