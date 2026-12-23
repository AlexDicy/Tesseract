<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, ref } from "vue"
import { RouterLink } from "vue-router"

import AppButton from "@/components/AppButton.vue"
import ListRow from "@/components/ListRow.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import TextField from "@/components/TextField.vue"
import { useCreateWorkspace, useWorkspaces } from "@/workspaces/queries"
import { ROLES } from "@/workspaces/roles"

const query = useWorkspaces()
const create = useCreateWorkspace()
const name = ref("")
/** Stays the same if the person tries again, so that only one is created. */
const newWorkspace = computed(() => ({ id: uuidv7(), name: name.value }))
</script>

<template>
  <PageSection title="Workspaces">
    <ul v-if="query.data.value">
      <ListRow
        v-for="workspace in query.data.value"
        :key="workspace.id"
        :title="workspace.name"
        :details="ROLES[workspace.role].yours"
      >
        <RouterLink
          :to="`/workspaces/${workspace.id}`"
          class="rounded-lg px-4 py-2.5 text-accent hover:bg-raised"
        >
          Members<span class="sr-only"> of {{ workspace.name }}</span>
        </RouterLink>
      </ListRow>
    </ul>
    <QueryStatus v-else :query />
    <form
      class="flex items-end gap-2"
      @submit.prevent="create.mutate(newWorkspace, { onSuccess: () => (name = '') })"
    >
      <TextField
        v-model="name"
        label="New workspace"
        placeholder="Such as Family"
        required
        maxlength="64"
      />
      <AppButton type="submit" :pending="create.isPending.value">Create</AppButton>
    </form>
    <MutationStatus :mutation="create" />
  </PageSection>
</template>
