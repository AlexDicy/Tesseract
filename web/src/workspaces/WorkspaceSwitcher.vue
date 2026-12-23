<script setup lang="ts">
import { computed } from "vue"

import { useWorkspace } from "./current-workspace"
import { useWorkspaces } from "./queries"

const current = useWorkspace()
const { data: workspaces } = useWorkspaces()

const currentId = computed({
  get: () => current.value.id,
  set(id) {
    const chosen = workspaces.value?.find((workspace) => workspace.id === id)
    if (chosen) current.value = chosen
  },
})
</script>

<template>
  <select
    v-if="workspaces && workspaces.length > 1"
    v-model="currentId"
    aria-label="Workspace"
    class="-ml-1 h-11 max-w-60 min-w-0 truncate rounded-lg bg-page font-semibold hover:bg-raised"
  >
    <option v-for="{ id, name } in workspaces" :key="id" :value="id">{{ name }}</option>
  </select>
  <span v-else class="truncate font-semibold">{{ current.name }}</span>
</template>
