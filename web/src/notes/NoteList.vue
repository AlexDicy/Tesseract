<script setup lang="ts">
import { RouterLink } from "vue-router"

import type { Note } from "@/api/types"
import { formatDay } from "@/components/dates"
import { photoAddress } from "@/photos/upload"
import StockLines from "@/places/StockLines.vue"
import { useWorkspace } from "@/workspaces/current-workspace"

defineProps<{ notes: Note[] }>()

const workspace = useWorkspace()
</script>

<template>
  <ul class="-mx-4 divide-y divide-line">
    <li v-for="note in notes" :key="note.id">
      <RouterLink :to="`/notes/${note.id}`" class="flex gap-4 px-4 py-4 hover:bg-raised">
        <img
          v-if="note.photo_ids[0]"
          :src="photoAddress(workspace.id, note.photo_ids[0], 'small')"
          alt=""
          loading="lazy"
          class="size-18 shrink-0 rounded-lg bg-raised object-cover"
        />
        <div class="min-w-0 grow">
          <p class="line-clamp-4 wrap-anywhere whitespace-pre-line">{{ note.text }}</p>
          <StockLines
            v-if="note.stock.length > 0"
            :stock="note.stock"
            :workspace-id="workspace.id"
            class="mt-1 text-sm"
          />
          <p v-if="note.context" class="mt-1 line-clamp-1 text-sm text-muted">
            {{ note.context }}
          </p>
          <time
            v-if="note.stock.length === 0"
            :datetime="note.created_at"
            class="mt-1 block text-sm text-muted"
          >
            {{ formatDay(note.created_at) }}
          </time>
        </div>
      </RouterLink>
    </li>
  </ul>
</template>
