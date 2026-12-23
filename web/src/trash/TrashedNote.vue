<script setup lang="ts">
import { computed } from "vue"

import type { DeletedNote, Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import { formatDay } from "@/components/dates"
import MutationStatus from "@/components/MutationStatus.vue"
import NoteSummary from "@/notes/NoteSummary.vue"

import { useDeleteForGood, useRestoreNote } from "./queries"

const { note, workspaceName = undefined } = defineProps<{
  note: DeletedNote
  workspaceName?: string
}>()
const emit = defineEmits<{ restored: [note: Note] }>()

const restore = useRestoreNote()
const remove = useDeleteForGood()

const details = computed(() =>
  [workspaceName, `Kept until ${formatDay(note.expires_at)}`].filter(Boolean).join(" · "),
)
</script>

<template>
  <li class="py-4">
    <NoteSummary :note :details />
    <div class="mt-3 flex justify-end gap-2">
      <ConfirmButton
        label="Delete now"
        :question="`Delete this ${note.stock.length > 0 ? 'item' : 'note'} for good? It can't be restored.`"
        :pending="remove.isPending.value"
        @confirm="remove.mutate(note)"
      />
      <AppButton
        :pending="restore.isPending.value"
        @click="restore.mutate(note, { onSuccess: (restored) => emit('restored', restored) })"
      >
        Restore
      </AppButton>
    </div>
    <MutationStatus :mutation="restore" />
    <MutationStatus :mutation="remove" />
  </li>
</template>
