<script setup lang="ts">
import { useId } from "vue"

import { useWorkspaces } from "./queries"

/** The id of the workspace. */
const model = defineModel<string>({ required: true })
const { data: workspaces } = useWorkspaces()
const id = useId()
</script>

<template>
  <!-- Most people have only one, so there is nothing to choose. -->
  <div v-if="workspaces && workspaces.length > 1">
    <label :for="id" class="mb-1 block text-sm text-muted">Workspace</label>
    <select :id v-model="model" class="h-11 rounded-lg border border-line bg-page px-3">
      <option v-for="workspace in workspaces" :key="workspace.id" :value="workspace.id">
        {{ workspace.name }}
      </option>
    </select>
  </div>
</template>
