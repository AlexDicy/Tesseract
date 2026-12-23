<script setup lang="ts">
import { computed } from "vue"
import { RouterLink } from "vue-router"

import AppIcon from "@/components/AppIcon.vue"
import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import RecentNotes from "@/notes/RecentNotes.vue"
import { canEdit, useWorkspace } from "@/workspaces/current-workspace"

import AddPlaceForm from "./AddPlaceForm.vue"
import PlaceSettings from "./PlaceSettings.vue"
import { usePlaces } from "./queries"
import { describePath, pathOf, placesIn } from "./tree"

/** Without an id, it shows the outermost places. */
const { placeId = undefined } = defineProps<{ placeId?: string }>()

const workspace = useWorkspace()
const query = usePlaces(workspace.value.id)
const places = computed(() => query.data.value ?? [])
const place = computed(() => pathOf(places.value, placeId).at(-1))
const inside = computed(() => placesIn(places.value, placeId || null))
</script>

<template>
  <AppPage :title="placeId ? (place?.name ?? 'Place') : 'Places'">
    <QueryStatus v-if="!query.data.value" :query />
    <p v-else-if="placeId && !place" class="text-muted">This place doesn't exist any more.</p>
    <!-- Forms start again for another place. -->
    <div v-else :key="placeId" class="space-y-8">
      <p v-if="place?.parent_id" class="-mt-3 text-sm text-muted">
        In {{ describePath(places, place.parent_id) }}
      </p>
      <div class="space-y-4">
        <ul v-if="inside.length > 0" aria-label="Places" class="-mx-4 divide-y divide-line">
          <li v-for="{ id, name } in inside" :key="id">
            <RouterLink
              :to="`/places/${id}`"
              class="flex min-h-14 items-center gap-2 px-4 hover:bg-raised"
            >
              <span class="min-w-0 grow truncate">{{ name }}</span>
              <AppIcon name="next" class="text-muted" />
            </RouterLink>
          </li>
        </ul>
        <p v-else-if="!place" class="text-muted">
          Add where you keep things, such as your home. Then add the rooms and shelves in it.
        </p>
        <AddPlaceForm v-if="canEdit(workspace)" :workspace-id="workspace.id" :parent="place" />
      </div>
      <template v-if="place">
        <section aria-label="Things here">
          <h2 class="font-semibold">Things here</h2>
          <RecentNotes :workspace-id="workspace.id" :place-id="place.id">
            <p class="mt-2 text-muted">Nothing here yet.</p>
          </RecentNotes>
        </section>
        <PlaceSettings v-if="canEdit(workspace)" :workspace-id="workspace.id" :place :places />
      </template>
    </div>
  </AppPage>
</template>
