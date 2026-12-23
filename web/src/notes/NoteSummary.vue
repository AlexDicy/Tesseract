<script setup lang="ts">
import type { Note } from "@/api/types"
import { photoAddress } from "@/photos/upload"
import StockLines from "@/places/StockLines.vue"

defineProps<{ note: Note; details?: string; seenFrom?: string }>()
</script>

<template>
  <div class="flex gap-4">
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
        :seen-from="seenFrom"
        class="mt-1 text-sm"
      />
      <p v-if="note.context" class="mt-1 line-clamp-1 text-sm text-muted">{{ note.context }}</p>
      <p v-if="details" class="mt-1 text-sm text-muted">{{ details }}</p>
    </div>
  </div>
</template>
