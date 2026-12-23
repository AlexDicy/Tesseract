<script setup lang="ts">
import { RouterLink } from "vue-router"

import type { Note } from "@/api/types"
import { formatDay } from "@/components/dates"
import { photoAddress } from "@/photos/upload"
import StockLines from "@/places/StockLines.vue"
import { useWorkspaces } from "@/workspaces/queries"

import { addressOf } from "./address"

const { showWorkspace } = defineProps<{ notes: Note[]; showWorkspace?: boolean }>()

const { data: workspaces } = useWorkspaces()

/** Items say where they are instead of when they were saved. */
const detailsOf = (note: Note) =>
  [
    showWorkspace && workspaces.value?.find(({ id }) => id === note.workspace_id)?.name,
    note.stock.length === 0 && formatDay(note.created_at),
  ]
    .filter(Boolean)
    .join(" · ")
</script>

<template>
  <ul class="-mx-4 divide-y divide-line">
    <li v-for="note in notes" :key="addressOf(note)">
      <RouterLink :to="addressOf(note)" class="flex gap-4 px-4 py-4 hover:bg-raised">
        <img
          v-if="note.photo_ids[0]"
          :src="photoAddress(note.workspace_id, note.photo_ids[0], 'small')"
          alt=""
          loading="lazy"
          class="size-18 shrink-0 rounded-lg bg-raised object-cover"
        />
        <div class="min-w-0 grow">
          <p class="line-clamp-4 wrap-anywhere whitespace-pre-line">{{ note.text }}</p>
          <StockLines
            v-if="note.stock.length > 0"
            :stock="note.stock"
            :workspace-id="note.workspace_id"
            class="mt-1 text-sm"
          />
          <p v-if="note.context" class="mt-1 line-clamp-1 text-sm text-muted">
            {{ note.context }}
          </p>
          <p v-if="detailsOf(note)" class="mt-1 text-sm text-muted">{{ detailsOf(note) }}</p>
        </div>
      </RouterLink>
    </li>
  </ul>
</template>
