<script setup lang="ts">
import { useWorkspaces } from "@/workspaces/queries"

/** The id of the only workspace to search, or nothing for all. */
const model = defineModel<string>({ required: true })
const { data: workspaces } = useWorkspaces()
</script>

<template>
  <select
    v-if="workspaces && workspaces.length > 1"
    v-model="model"
    aria-label="Search in"
    class="h-11 max-w-60 min-w-0 truncate rounded-lg bg-page hover:bg-raised"
  >
    <option value="">All workspaces</option>
    <option v-for="{ id, name } in workspaces" :key="id" :value="id">{{ name }}</option>
  </select>
</template>
