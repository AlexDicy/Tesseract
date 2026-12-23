<script setup lang="ts">
import type { AccessToken } from "@/api/types"
import ConfirmButton from "@/components/ConfirmButton.vue"
import CopyField from "@/components/CopyField.vue"
import { formatDay } from "@/components/dates"
import ListRow from "@/components/ListRow.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import ConnectAiApp from "./ConnectAiApp.vue"
import { useAccessTokens, useDeleteAccessToken } from "./queries"

const address = `${location.origin}/mcp`
const query = useAccessTokens()
const remove = useDeleteAccessToken()

function describe({ website, workspace_name, read_only, last_used_at }: AccessToken) {
  const access = read_only ? "can search" : "can search, save and move items"
  const use = last_used_at ? `last used ${formatDay(last_used_at)}` : "not used yet"
  return [website, workspace_name, access, use].filter(Boolean).join(", ")
}
</script>

<template>
  <PageSection title="AI apps">
    <p class="text-sm text-muted">
      Let Claude and other AI apps use the notes and items of one workspace. What they find is sent
      to the company that runs the app.
    </p>
    <ul v-if="query.data.value">
      <ListRow
        v-for="token in query.data.value"
        :key="token.id"
        :title="token.name"
        :details="describe(token)"
      >
        <ConfirmButton
          label="Remove"
          :question="`Remove ${token.name}? It can no longer use your notes and items.`"
          :pending="remove.isPending.value"
          @confirm="remove.mutate(token.id)"
        />
      </ListRow>
    </ul>
    <QueryStatus v-else :query />
    <MutationStatus :mutation="remove" />
    <CopyField
      label="Add this address to the app, in Claude as a custom connector"
      :text="address"
    />
    <p class="text-sm text-muted">The app then brings you here to choose what it can use.</p>
    <details>
      <summary class="min-h-11 content-center">Use an access token instead</summary>
      <ConnectAiApp :address />
    </details>
  </PageSection>
</template>
