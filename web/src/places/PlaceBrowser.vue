<script setup lang="ts">
import { computed } from "vue"

import type { Place } from "@/api/types"
import AppIcon from "@/components/AppIcon.vue"

import AddPlaceForm from "./AddPlaceForm.vue"
import { pathOf, placesIn } from "./tree"

/** Goes through the tree one place at a time. */
const { places } = defineProps<{ workspaceId: string; places: Place[] }>()
/** The id of the place whose contents are shown, or null for the outermost places. */
const openedId = defineModel<string | null>({ required: true })

const path = computed(() => pathOf(places, openedId.value))
</script>

<template>
  <nav aria-label="Path" class="-mx-1 flex flex-wrap items-center text-sm">
    <button
      type="button"
      class="min-h-9 rounded px-1 text-accent hover:bg-raised"
      @click="openedId = null"
    >
      All places
    </button>
    <template v-for="place in path" :key="place.id">
      <span aria-hidden="true" class="text-muted">›</span>
      <button
        type="button"
        class="min-h-9 rounded px-1 text-accent hover:bg-raised"
        @click="openedId = place.id"
      >
        {{ place.name }}
      </button>
    </template>
  </nav>

  <ul class="-mx-2">
    <li v-for="place in placesIn(places, openedId)" :key="place.id">
      <button
        type="button"
        class="flex min-h-12 w-full items-center gap-2 rounded-lg px-2 text-left hover:bg-raised"
        @click="openedId = place.id"
      >
        <span class="min-w-0 grow truncate">{{ place.name }}</span>
        <AppIcon name="next" class="text-muted" />
      </button>
    </li>
  </ul>

  <!-- A new form for each place, so that it starts empty. -->
  <AddPlaceForm
    :key="openedId ?? ''"
    :workspace-id="workspaceId"
    :parent="path.at(-1)"
    @added="openedId = $event.id"
  />
</template>
