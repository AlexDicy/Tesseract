<script setup lang="ts">
import { computed, useId } from "vue"

import CheckboxField from "@/components/CheckboxField.vue"

import { type AppAccess, chooseWorkspaces, savable } from "./app-access"
import { useWorkspaces } from "./queries"

const model = defineModel<AppAccess>({ required: true })
const { data } = useWorkspaces()
const workspaces = computed(() => data.value ?? [])
const id = useId()

const chosen = computed({
  get: () => [model.value.workspaceId, ...model.value.otherWorkspaceIds].filter(Boolean),
  set: (ids) => (model.value = chooseWorkspaces(model.value, ids, workspaces.value)),
})
const destinations = computed(() => savable(workspaces.value, chosen.value))

const toggle = (id: string, isChosen: boolean) =>
  (chosen.value = isChosen ? [...chosen.value, id] : chosen.value.filter((other) => other !== id))
const saveIn = (workspaceId: string) =>
  (model.value = {
    ...model.value,
    workspaceId,
    otherWorkspaceIds: chosen.value.filter((id) => id !== workspaceId),
  })
</script>

<template>
  <div class="space-y-3">
    <!-- Most people have only one, so there is nothing to choose. -->
    <fieldset v-if="workspaces.length > 1">
      <legend class="text-sm text-muted">Workspaces it can use</legend>
      <CheckboxField
        v-for="workspace in workspaces"
        :key="workspace.id"
        :label="workspace.name"
        :model-value="chosen.includes(workspace.id)"
        @update:model-value="toggle(workspace.id, $event)"
      />
      <p v-if="chosen.length === 0" role="alert" class="text-danger">Choose at least one.</p>
    </fieldset>
    <CheckboxField
      :model-value="model.readOnly"
      label="Can only search, not save"
      @update:model-value="model = { ...model, readOnly: $event }"
    />
    <div v-if="!model.readOnly && destinations.length > 1">
      <label :for="id" class="mb-1 block text-sm text-muted">
        Saves in, unless you tell it another one
      </label>
      <select
        :id
        :value="model.workspaceId"
        class="h-11 max-w-full rounded-lg border border-line bg-page px-3"
        @change="saveIn(($event.target as HTMLSelectElement).value)"
      >
        <option v-for="workspace in destinations" :key="workspace.id" :value="workspace.id">
          {{ workspace.name }}
        </option>
      </select>
    </div>
  </div>
</template>
