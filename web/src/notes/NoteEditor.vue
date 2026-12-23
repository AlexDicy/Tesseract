<script setup lang="ts">
import { computed } from "vue"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import { useGoBack } from "@/components/go-back"
import ConfirmButton from "@/components/ConfirmButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import { useForgetUnsentNote, useUnsentNote } from "@/offline/queries"
import UnsentNotice from "@/offline/UnsentNotice.vue"

import { useDraft, useDraftFields } from "./drafts"
import { fieldsOf } from "./fields"
import NoteForm from "./NoteForm.vue"
import { useUpdateNote } from "./queries"

const { note, workspaceId } = defineProps<{ note: Note; workspaceId: string }>()

const draft = useDraft(workspaceId, note.id)
const fields = useDraftFields(
  draft,
  () => fieldsOf(note),
  () => ({ id: note.id, basedOn: note.updated_at }),
)
const update = useUpdateNote(() => note, draft)
const { data: unsent } = useUnsentNote(note.id)
const forget = useForgetUnsentNote()
const goBack = useGoBack()

const changedElsewhere = computed(() => draft.value && draft.value.basedOn !== note.updated_at)

function save() {
  if (draft.value || unsent.value?.problem) update.mutate(fields.value, { onSuccess: goBack })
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
    <UnsentNotice v-if="unsent" :unsent />
    <MutationStatus :mutation="update" />

    <template #actions>
      <AppButton v-if="draft" kind="quiet" @click="draft = undefined">Discard changes</AppButton>
      <ConfirmButton
        v-else-if="unsent"
        label="Don't send"
        :question="
          unsent.original
            ? 'Discard your change, and keep what was there before?'
            : 'Delete this? It is only on this device.'
        "
        :answer="unsent.original ? 'Discard' : 'Delete'"
        @confirm="forget.mutate(note.id, { onSuccess: goBack })"
      />
    </template>
  </NoteForm>
</template>
