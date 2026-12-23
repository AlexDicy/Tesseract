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
const name = ref("")
const access = useAppAccess()

const secret = computed(() => create.data.value?.secret)
const claudeCode = computed(
  () =>
    `claude mcp add --transport http --scope user tesseract ${address}` +
    ` --header "Authorization: Bearer ${secret.value}"`,
)

function connect() {
  const { workspaceId, otherWorkspaceIds, rights } = access.value
  const token = {
    id: id.value,
    name: name.value,
    ...rights,
    other_workspace_ids: otherWorkspaceIds,
  }
  create.mutate({ workspaceId, token }, { onSuccess: () => (id.value = uuidv7()) })
}
</script>

<template>
  <div v-if="secret" class="space-y-3">
    <CopyField label="Access token, which you can't see again after this" :text="secret" />
    <p class="text-sm text-muted">
      Enter it in the app next to the address above. If the app asks for a header instead, use the
      name “Authorization” and the value “Bearer”, a space, and the token.
    </p>
    <details>
      <summary class="min-h-11 content-center">Command for Claude Code</summary>
      <CopyField label="Run this on the computer with Claude Code" :text="claudeCode" />
    </details>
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
