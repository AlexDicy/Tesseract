<script setup lang="ts">
import { RouterLink } from "vue-router"

import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import NewItemPage from "@/notes/NewItemPage.vue"
import NewNotePage from "@/notes/NewNotePage.vue"
import { canEdit, useWorkspace } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import { useShared } from "./queries"

const { sharedId } = defineProps<{ sharedId: string }>()

const query = useShared(sharedId)
const { data: workspaces } = useWorkspaces()
const workspace = useWorkspace()
const editable = workspaces.value?.find(canEdit)
if (!canEdit(workspace.value) && editable) workspace.value = editable

// Asks the browser not to delete it when the device runs out of space.
void navigator.storage?.persist?.()
</script>

<template>
  <AppPage v-if="!editable" title="Shared">
    <p>You can only read here, so this can't be saved. It stays on this device for now.</p>
  </AppPage>
  <component
    :is="query.data.value.photos.length > 0 ? NewItemPage : NewNotePage"
    v-else-if="query.data.value"
    :shared="query.data.value"
  />
  <AppPage v-else title="Shared">
    <p v-if="query.data.value === null">
      This was already saved or discarded.
      <RouterLink to="/" class="text-accent underline">See your notes</RouterLink>
    </p>
    <QueryStatus v-else :query />
  </AppPage>
</template>
