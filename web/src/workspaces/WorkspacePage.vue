<script setup lang="ts">
import { computed } from "vue"

import AppPage from "@/components/AppPage.vue"

import MemberList from "./MemberList.vue"
import { useWorkspaces } from "./queries"
import ShareForm from "./ShareForm.vue"

const { workspaceId } = defineProps<{ workspaceId: string }>()

const { data: workspaces } = useWorkspaces()
const workspace = computed(() => workspaces.value?.find(({ id }) => id === workspaceId))
</script>

<template>
  <AppPage :title="workspace?.name ?? 'Workspace not found'">
    <div v-if="workspace" class="space-y-8">
      <ShareForm v-if="workspace.role === 'owner'" :workspace-id="workspace.id" />
      <MemberList :workspace-id="workspace.id" :can-remove="workspace.role === 'owner'" />
    </div>
  </AppPage>
</template>
