<script setup lang="ts">
import type { Place } from "@/api/types"
import AppIcon from "@/components/AppIcon.vue"

import { describePath } from "./tree"

/** Places from anywhere in the tree, so each is shown with its whole path. */
defineProps<{ label: string; options: Place[]; places: Place[] }>()
const emit = defineEmits<{ choose: [id: string] }>()
</script>

<template>
  <ul :aria-label="label" class="-mx-2">
    <li v-for="{ id } in options" :key="id">
      <button
        type="button"
        class="flex min-h-12 w-full items-center gap-2 rounded-lg px-2 py-2 text-left hover:bg-raised"
        @click="emit('choose', id)"
      >
        <AppIcon name="pin" class="text-muted" />
        <span class="min-w-0 wrap-anywhere">{{ describePath(places, id) }}</span>
      </button>
    </li>
  </ul>
</template>
