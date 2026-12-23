<script setup lang="ts">
import { computed } from "vue"

import { canEdit, useWorkspace } from "./current-workspace"
import { useWorkspaces } from "./queries"

const { onlyEditable } = defineProps<{ onlyEditable?: boolean }>()
/** Just before it happens. */
const emit = defineEmits<{ switch: [workspaceId: string] }>()

const current = useWorkspace()
const { data: workspaces } = useWorkspaces()

const choices = computed(() =>
  workspaces.value?.filter((workspace) => !onlyEditable || canEdit(workspace)),
)
const currentId = computed({
  get: () => current.value.id,
  set(id) {
    const chosen = workspaces.value?.find((workspace) => workspace.id === id)
    if (!chosen) return
    emit("switch", chosen.id)
    current.value = chosen
  },
})
</script>

<template>
  <select
    v-if="choices && choices.length > 1"
    v-model="currentId"
    aria-label="Workspace"
    class="-ml-1 h-11 max-w-60 min-w-0 truncate rounded-lg bg-page font-semibold hover:bg-raised"
  >
    <option v-for="{ id, name } in choices" :key="id" :value="id">{{ name }}</option>
  </select>
  <span v-else class="truncate font-semibold">{{ current.name }}</span>
</template>
