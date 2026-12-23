<script setup lang="ts">
import { computed } from "vue"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"

import { fieldsOf, useDraft, useDraftFields } from "./drafts"
import NoteForm from "./NoteForm.vue"
import { useUpdateNote } from "./queries"

const { note, workspaceId } = defineProps<{ note: Note; workspaceId: string }>()

const draft = useDraft(workspaceId, note.id)
const fields = useDraftFields(
  draft,
  () => fieldsOf(note),
  () => ({ id: note.id, basedOn: note.updated_at }),
)
const update = useUpdateNote(workspaceId, draft)
const goBack = useGoBack()

const changedElsewhere = computed(() => draft.value && draft.value.basedOn !== note.updated_at)

function save() {
  if (draft.value) update.mutate({ id: note.id, ...fields.value }, { onSuccess: goBack })
  else goBack()
}
</script>

<template>
  <NoteForm
    v-model="fields"
    :workspace-id="workspaceId"
    :pending="update.isPending.value"
    @save="save"
  >
    <p v-if="changedElsewhere" role="status">
      This was changed somewhere else after you began. Saving replaces that text, which stays in the
      earlier versions.
    </p>
    <MutationStatus :mutation="update" />

    <template #actions>
      <AppButton v-if="draft" kind="quiet" @click="draft = undefined">Discard changes</AppButton>
    </template>
  </NoteForm>
</template>
