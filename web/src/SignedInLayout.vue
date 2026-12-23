<script setup lang="ts">
import { RouterView, useRoute } from "vue-router"

import QueryStatus from "./components/QueryStatus.vue"
import { provideWorkspace } from "./workspaces/current-workspace"
import { useWorkspaces } from "./workspaces/queries"

const address = useRoute()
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
  <div v-else class="space-y-4 p-6">
    <QueryStatus :query />
    <p v-if="address.params.sharedId" class="appear-late">
      What you shared is kept on this device until you save it.
    </p>
  </div>
</template>
