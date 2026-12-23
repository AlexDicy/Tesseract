<script setup lang="ts">
import { ref, useId } from "vue"

import { describeError, hasCode } from "@/api/errors"
import type { Role } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import TextField from "@/components/TextField.vue"

import { useShareWorkspace } from "./queries"
import { ROLES } from "./roles"

const { workspaceId } = defineProps<{ workspaceId: string }>()

const share = useShareWorkspace(workspaceId)
const userName = ref("")
const role = ref<Role>("editor")
const roleId = useId()

const describe = (error: unknown) =>
  hasCode(error, "not_found") ? "Nobody here has this name." : describeError(error)
</script>

<template>
  <PageSection title="Share">
    <form
      class="flex flex-wrap items-end gap-2"
      @submit.prevent="share.mutate({ userName, role }, { onSuccess: () => (userName = '') })"
    >
      <TextField
        v-model="userName"
        label="User name"
        required
        autocapitalize="none"
        autocomplete="off"
      />
      <div>
        <label :for="roleId" class="mb-1 block text-sm text-muted">Role</label>
        <select :id="roleId" v-model="role" class="h-11 rounded-lg border border-line bg-page px-3">
          <option v-for="({ name }, value) in ROLES" :key="value" :value>{{ name }}</option>
        </select>
      </div>
      <AppButton type="submit" :pending="share.isPending.value">Share</AppButton>
    </form>
    <p v-if="role === 'owner'" class="text-sm text-muted">
      Owners can also share the workspace. They can't be removed later.
    </p>
    <MutationStatus :mutation="share" :describe />
  </PageSection>
</template>
