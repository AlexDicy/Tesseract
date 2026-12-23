<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, ref } from "vue"

import AppButton from "@/components/AppButton.vue"
import CopyField from "@/components/CopyField.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import TextField from "@/components/TextField.vue"
import { useAppAccess } from "@/workspaces/app-access"
import AppAccessFields from "@/workspaces/AppAccessFields.vue"

import { useCreateAccessToken } from "./queries"

const { address } = defineProps<{ address: string }>()

const create = useCreateAccessToken()
/** Stays the same if the person tries again, so that only one is created. */
const id = ref(uuidv7())
const name = ref("Claude Code")
const access = useAppAccess()

const command = computed(
  () =>
    `claude mcp add --transport http --scope user tesseract ${address}` +
    ` --header "Authorization: Bearer ${create.data.value?.secret}"`,
)

function connect() {
  const { workspaceId, otherWorkspaceIds, readOnly } = access.value
  const token = {
    id: id.value,
    name: name.value,
    read_only: readOnly,
    other_workspace_ids: otherWorkspaceIds,
  }
  create.mutate({ workspaceId, token }, { onSuccess: () => (id.value = uuidv7()) })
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
    <TextField v-model="name" label="Name of the app" required maxlength="64" />
    <AppAccessFields v-model="access" />
    <MutationStatus :mutation="create" />
    <AppButton
      type="submit"
      :pending="create.isPending.value"
      :disabled="create.isPending.value || !access.workspaceId"
    >
      Connect
    </AppButton>
  </form>
</template>
