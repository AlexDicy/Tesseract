<script setup lang="ts">
import { computed } from "vue"
import { RouterLink } from "vue-router"

import AppIcon from "@/components/AppIcon.vue"
import AppPage from "@/components/AppPage.vue"
import FloatingLinks from "@/components/FloatingLinks.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { useDraft } from "@/notes/drafts"
import RecentNotes from "@/notes/RecentNotes.vue"
import { canEdit } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import AddPlaceInside from "./AddPlaceInside.vue"
import { placeAddress } from "./address"
import PlaceList from "./PlaceList.vue"
import PlaceMenu from "./PlaceMenu.vue"
import { usePlaces } from "./queries"
import { pathOf, placesIn } from "./tree"

const { workspaceId, placeId } = defineProps<{ workspaceId: string; placeId: string }>()

const { data: workspaces } = useWorkspaces()
const workspace = computed(() => workspaces.value?.find(({ id }) => id === workspaceId))
const isEditable = computed(() => Boolean(workspace.value && canEdit(workspace.value)))
const query = usePlaces(workspaceId)
const places = computed(() => query.data.value ?? [])
const path = computed(() => pathOf(places.value, placeId))
const place = computed(() => path.value.at(-1))
const inside = computed(() => placesIn(places.value, placeId))
const itemDraft = computed(() => useDraft(workspaceId, `new-item/${placeId}`).value)
</script>

<template>
  <AppPage
    :title="place?.name ?? 'Place'"
    :details="workspaces && workspaces.length > 1 ? workspace?.name : undefined"
  >
    <template v-if="place" #actions>
      <PlaceMenu
        :key="place.id"
        :workspace-id="workspaceId"
        :place
        :places
        :editable="isEditable"
      />
    </template>

    <QueryStatus v-if="!query.data.value" :query />
    <p v-else-if="!place" class="text-muted">This place doesn't exist any more.</p>
    <!-- Starts again for another place. -->
    <div v-else :key="placeId" class="space-y-4">
      <nav aria-label="Path" class="-mt-3 -ml-1 flex flex-wrap items-center text-sm">
        <RouterLink to="/places" class="rounded px-1 py-2 text-accent hover:bg-raised">
          Places
        </RouterLink>
        <template v-for="{ id, name } in path.slice(0, -1)" :key="id">
          <AppIcon name="next" class="size-3.5 text-muted" />
          <RouterLink
            :to="placeAddress(workspaceId, id)"
            class="rounded px-1 py-2 wrap-anywhere text-accent hover:bg-raised"
          >
            {{ name }}
          </RouterLink>
        </template>
      </nav>

      <div v-if="inside.length > 0 || isEditable" class="space-y-3">
        <PlaceList v-if="inside.length > 0" :workspace-id="workspaceId" :places="inside" />
        <AddPlaceInside v-if="isEditable" :workspace-id="workspaceId" :parent="place" />
      </div>

      <section aria-label="Things here">
        <h2 class="font-semibold">Things here</h2>
        <RecentNotes :workspace-id="workspaceId" :place-id="placeId">
          <p class="mt-2 text-muted">Nothing here yet.</p>
        </RecentNotes>
      </section>
      <FloatingLinks
        v-if="isEditable"
        :links="[
          {
            to: `${placeAddress(workspaceId, placeId)}/new-item`,
            label: itemDraft ? 'Continue item' : 'New item here',
          },
        ]"
      />
    </div>
  </AppPage>
</template>
