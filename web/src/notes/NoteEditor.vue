<script setup lang="ts">
import { computed } from "vue"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"

import { fieldsOf, useDraft, useDraftFields } from "./drafts"
import NoteForm from "./NoteForm.vue"
import { useDeleteNote, useUpdateNote } from "./queries"

const { note, workspaceId } = defineProps<{ note: Note; workspaceId: string }>()

const draft = useDraft(workspaceId, note.id)
const fields = useDraftFields(
  draft,
  () => fieldsOf(note),
  () => ({ id: note.id, basedOn: note.updated_at }),
)
const update = useUpdateNote(workspaceId, draft)
const remove = useDeleteNote(workspaceId)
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
      This was changed somewhere else after you began. Saving replaces that version.
    </p>
    <MutationStatus :mutation="update" />
    <MutationStatus :mutation="remove" />

    <template #actions>
      <AppButton v-if="draft" kind="quiet" @click="draft = undefined">Discard changes</AppButton>
      <ConfirmButton
        class="ml-auto"
        label="Delete"
        :question="`Delete this ${note.stock.length > 0 ? 'item' : 'note'}? It can't be restored.`"
        :pending="remove.isPending.value"
        @confirm="remove.mutate(note.id, { onSuccess: goBack })"
      />
    </template>
  </NoteForm>
</template>
