<script setup lang="ts">
import { RouterView } from "vue-router"

import QueryStatus from "./components/QueryStatus.vue"
import { provideWorkspace } from "./workspaces/current-workspace"
import { useWorkspaces } from "./workspaces/queries"

const query = useWorkspaces()
const workspace = provideWorkspace(query.data)
</script>

<template>
  <RouterView v-if="workspace" v-slot="{ Component, route }">
    <!-- Keeps the question and its results while a note is open. -->
    <KeepAlive include="HomePage">
      <component :is="Component" :key="`${workspace.id}/${route.params.workspaceId}`" />
    </KeepAlive>
  </RouterView>
  <QueryStatus v-else :query class="p-6" />
</template>
