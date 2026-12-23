<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, ref } from "vue"

import AppButton from "@/components/AppButton.vue"
import CheckboxField from "@/components/CheckboxField.vue"
import CopyField from "@/components/CopyField.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import TextField from "@/components/TextField.vue"
import { useWorkspace } from "@/workspaces/current-workspace"
import WorkspaceField from "@/workspaces/WorkspaceField.vue"

import { useCreateAccessToken } from "./queries"

const { address } = defineProps<{ address: string }>()

const create = useCreateAccessToken()
/** Stays the same if the person tries again, so that only one is created. */
const id = ref(uuidv7())
const name = ref("Claude Code")
const workspaceId = ref(useWorkspace().value.id)
const readOnly = ref(false)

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
      <WorkspaceField v-model="workspaceId" />
      <AppButton type="submit" :pending="create.isPending.value">Connect</AppButton>
    </div>
    <CheckboxField v-model="readOnly" label="Can only search, not save" />
    <MutationStatus :mutation="create" />
  </form>
</template>
