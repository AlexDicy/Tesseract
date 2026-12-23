<script setup lang="ts">
import type { Note, Workspace } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import AppDialog from "@/components/AppDialog.vue"
import MutationStatus from "@/components/MutationStatus.vue"

import { useMoveNote } from "./queries"

const { note } = defineProps<{ note: Note; workspaces: Workspace[]; hasUnsavedChanges: boolean }>()
const emit = defineEmits<{ moved: [note: Note] }>()
const isOpen = defineModel<boolean>("open", { required: true })

const move = useMoveNote(note)
</script>

<template>
  <AppDialog v-model:open="isOpen" label="Move to another workspace">
    <h2 class="font-semibold">Move to</h2>
    <p v-if="hasUnsavedChanges" class="mt-3">Save or discard your changes first.</p>
    <ul v-else class="mt-3 space-y-2">
      <li v-for="{ id, name } in workspaces" :key="id">
        <AppButton
          class="w-full"
          :pending="move.isPending.value"
          @click="move.mutate(id, { onSuccess: (moved) => emit('moved', moved) })"
        >
          <span class="truncate">{{ name }}</span>
        </AppButton>
      </li>
    </ul>
    <MutationStatus :mutation="move" class="mt-3" />
    <p class="mt-3 text-sm text-muted">
      Everyone in that workspace can then see it, also its earlier versions.
      <template v-if="note.stock.length > 0">Its photos and places move along.</template>
    </p>
    <div class="mt-5 flex justify-end">
      <AppButton kind="quiet" @click="isOpen = false">Cancel</AppButton>
    </div>
  </AppDialog>
</template>
