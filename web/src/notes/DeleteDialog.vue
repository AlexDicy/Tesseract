<script setup lang="ts">
import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import AppDialog from "@/components/AppDialog.vue"
import MutationStatus from "@/components/MutationStatus.vue"

import { useDeleteNote } from "./queries"

const { note } = defineProps<{ note: Note }>()
const emit = defineEmits<{ deleted: [] }>()
const isOpen = defineModel<boolean>("open", { required: true })

const remove = useDeleteNote(note.workspace_id)
const question = `Delete this ${note.stock.length > 0 ? "item" : "note"}?`
</script>

<template>
  <AppDialog v-model:open="isOpen" :label="question">
    <p>{{ question }}</p>
    <p class="mt-1 text-sm text-muted">
      You can restore it for 30 days, from the trash in the settings.
    </p>
    <MutationStatus :mutation="remove" class="mt-3" />
    <div class="mt-5 flex justify-end gap-2">
      <AppButton kind="quiet" @click="isOpen = false">Cancel</AppButton>
      <AppButton
        kind="danger"
        :pending="remove.isPending.value"
        @click="remove.mutate(note.id, { onSuccess: () => emit('deleted') })"
      >
        Delete
      </AppButton>
    </div>
  </AppDialog>
</template>
