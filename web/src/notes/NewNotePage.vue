<script setup lang="ts">
import AppPage from "@/components/AppPage.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import type { Shared } from "@/sharing/inbox"
import WorkspaceSwitcher from "@/workspaces/WorkspaceSwitcher.vue"

import { useNewNote } from "./new-note"
import NoteForm from "./NoteForm.vue"

const { shared = undefined } = defineProps<{ shared?: Shared }>()

const { workspaceId, fields, create, save, discard, takeWordsTo } = useNewNote(
  "new",
  () => ({ text: "", context: "", stock: [], photoIds: [] }),
  shared,
)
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
      <MutationStatus :mutation="create" />
      <template v-if="shared" #actions>
        <ConfirmButton label="Discard" question="Discard what you shared?" @confirm="discard" />
      </template>
    </NoteForm>
  </AppPage>
</template>
