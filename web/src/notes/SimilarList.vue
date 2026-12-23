<script setup lang="ts">
import { computed } from "vue"
import { RouterLink } from "vue-router"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import { photoAddress } from "@/photos/upload"
import StockLines from "@/places/StockLines.vue"
import { canEdit } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import { addressOf } from "./address"

/** The closest ones may still be something else, so this leaves the decision to the person. */
const { notes } = defineProps<{
  title: string
  /** What the button of each note does. */
  action: string
  notes: Note[]
  /** Belongs to an earlier text. */
  outdated: boolean
  disabled: boolean
}>()
const emit = defineEmits<{ choose: [note: Note] }>()

const { data: workspaces } = useWorkspaces()
const similar = computed(() =>
  notes.map((note) => ({
    note,
    workspace: workspaces.value?.find(({ id }) => id === note.workspace_id),
  })),
)
</script>

<template>
  <section :aria-label="title">
    <h2 class="text-sm font-medium">{{ title }}</h2>
    <ul
      class="mt-1.5 divide-y divide-line rounded-lg border border-line"
      :class="{ 'opacity-50': outdated }"
    >
      <li
        v-for="{ note, workspace } in similar"
        :key="note.id"
        class="flex flex-col items-start gap-3 p-3 sm:flex-row sm:items-center"
      >
        <RouterLink :to="addressOf(note)" class="flex min-w-0 grow items-center gap-3">
          <img
            v-if="note.photo_ids[0]"
            :src="photoAddress(note.workspace_id, note.photo_ids[0], 'small')"
            alt=""
            class="size-12 shrink-0 rounded-lg bg-raised object-cover"
          />
          <div class="min-w-0 text-sm">
            <p class="line-clamp-2 text-base wrap-anywhere">{{ note.text }}</p>
            <StockLines
              v-if="note.stock.length > 0"
              :stock="note.stock"
              :workspace-id="note.workspace_id"
            />
            <p v-if="workspaces && workspaces.length > 1" class="text-muted">
              {{ workspace?.name }}
            </p>
          </div>
        </RouterLink>
        <AppButton v-if="workspace && canEdit(workspace)" :disabled @click="emit('choose', note)">
          {{ action }}
        </AppButton>
      </li>
    </ul>
  </section>
</template>
