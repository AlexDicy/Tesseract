<script setup lang="ts">
import { computed } from "vue"

import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { canEdit, useWorkspace } from "@/workspaces/current-workspace"
import WorkspaceSwitcher from "@/workspaces/WorkspaceSwitcher.vue"

import AddPlaceForm from "./AddPlaceForm.vue"
import PlaceList from "./PlaceList.vue"
import { usePlaces } from "./queries"
import { placesIn } from "./tree"

const workspace = useWorkspace()
const query = usePlaces(workspace.value.id)
const outermost = computed(() => placesIn(query.data.value ?? [], null))
</script>

<template>
  <AppPage title="Places">
    <template #actions><WorkspaceSwitcher class="mr-2.5" /></template>
    <QueryStatus v-if="!query.data.value" :query />
    <div v-else class="space-y-4">
      <PlaceList v-if="outermost.length > 0" :workspace-id="workspace.id" :places="outermost" />
      <p v-else class="text-muted">
        Add where you keep things, such as your home. Then add the rooms and shelves in it.
      </p>
      <AddPlaceForm v-if="canEdit(workspace)" :workspace-id="workspace.id" />
    </div>
  </AppPage>
</template>
