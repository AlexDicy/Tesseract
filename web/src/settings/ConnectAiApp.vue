<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, ref, useId } from "vue"

import AppButton from "@/components/AppButton.vue"
import CopyField from "@/components/CopyField.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import TextField from "@/components/TextField.vue"
import { useWorkspace } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import { useCreateAccessToken } from "./queries"

const address = `${location.origin}/mcp`

const { data: workspaces } = useWorkspaces()
const create = useCreateAccessToken()
/** Stays the same if the person tries again, so that only one is created. */
const id = ref(uuidv7())
const name = ref("Claude Code")
const workspaceId = ref(useWorkspace().value.id)
const readOnly = ref(false)
const workspaceField = useId()

const command = computed(
  () =>
    `claude mcp add --transport http --scope user tesseract ${address}` +
    ` --header "Authorization: Bearer ${create.data.value?.secret}"`,
)

function connect() {
  const token = { id: id.value, name: name.value, read_only: readOnly.value }
  create.mutate(
    { workspaceId: workspaceId.value, token },
    { onSuccess: () => (id.value = uuidv7()) },
  )
}
</script>

<template>
  <div v-if="create.data.value" class="space-y-3">
    <CopyField label="Run this on the computer with Claude Code" :text="command" />
    <p class="text-sm text-muted">
      Other apps need the address {{ address }} and the access token, which is the part after
      “Bearer”. You can't see it again after this.
    </p>
    <AppButton @click="create.reset()">Done</AppButton>
  </div>
  <form v-else class="space-y-3" @submit.prevent="connect">
    <div class="flex flex-wrap items-end gap-2">
      <TextField v-model="name" label="Name of the app" required maxlength="64" />
      <div v-if="workspaces && workspaces.length > 1">
        <label :for="workspaceField" class="mb-1 block text-sm text-muted">Workspace</label>
        <select
          :id="workspaceField"
          v-model="workspaceId"
          class="h-11 rounded-lg border border-line bg-page px-3"
        >
          <option v-for="workspace in workspaces" :key="workspace.id" :value="workspace.id">
            {{ workspace.name }}
          </option>
        </select>
      </div>
      <AppButton type="submit" :pending="create.isPending.value">Connect</AppButton>
    </div>
    <label class="flex min-h-11 items-center gap-2">
      <input v-model="readOnly" type="checkbox" class="size-5 accent-accent" />
      Can only search, not save
    </label>
    <MutationStatus :mutation="create" />
  </form>
</template>
