<script setup lang="ts">
import { RouterLink } from "vue-router"

import type { Note } from "@/api/types"
import { formatDay } from "@/components/dates"

defineProps<{ notes: Note[] }>()
</script>

<template>
  <ul class="-mx-4 divide-y divide-line">
    <li v-for="note in notes" :key="note.id">
      <RouterLink :to="`/notes/${note.id}`" class="block px-4 py-4 hover:bg-raised">
        <p class="line-clamp-4 wrap-anywhere whitespace-pre-line">{{ note.text }}</p>
        <p v-if="note.context" class="mt-1 line-clamp-1 text-sm text-muted">{{ note.context }}</p>
        <time :datetime="note.created_at" class="mt-1 block text-sm text-muted">
          {{ formatDay(note.created_at) }}
        </time>
      </RouterLink>
    </li>
  </ul>
</template>
