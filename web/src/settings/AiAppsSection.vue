<script setup lang="ts">
import { ref } from "vue"

import type { AccessToken } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import CopyField from "@/components/CopyField.vue"
import { formatDay } from "@/components/dates"
import ListRow from "@/components/ListRow.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import AppRightsDialog from "./AppRightsDialog.vue"
import ConnectAiApp from "./ConnectAiApp.vue"
import { useAccessTokens, useDeleteAccessToken } from "./queries"

const address = `${location.origin}/mcp`
const query = useAccessTokens()
const remove = useDeleteAccessToken()

const changing = ref<AccessToken>()

const list = new Intl.ListFormat("en")

function describeRights(token: AccessToken) {
  const { read_only, can_change_texts, can_see_photos, can_delete_and_restore, can_move } = token
  const rights = [
    "search",
    !read_only && "save",
    !read_only && can_change_texts && "change texts",
    !read_only && can_delete_and_restore && "delete and restore",
    !read_only && can_move && token.other_workspace_names.length > 0 && "move to other workspaces",
    can_see_photos && "see photos",
  ]
  return `can ${list.format(rights.filter((right) => typeof right === "string"))}`
}

function describe(token: AccessToken) {
  const { website, workspace_name, other_workspace_names, read_only, last_used_at } = token
  const workspaces = list.format([workspace_name, ...other_workspace_names])
  const savesIn = !read_only && other_workspace_names.length > 0 && `saves in ${workspace_name}`
  const use = last_used_at ? `last used ${formatDay(last_used_at)}` : "not used yet"
  return [website, workspaces, describeRights(token), savesIn, use].filter(Boolean).join(", ")
}
</script>

<template>
  <PageSection title="AI apps">
    <p class="text-sm text-muted">
      Let Claude, ChatGPT, Gemini and other AI apps use your notes and items. They can find
      everything in the workspaces you choose, with places and the codes in photos. They see the
      photos only if you allow it, and never where a photo was taken. What an app finds is sent to
      the company that runs it.
    </p>
    <ul v-if="query.data.value">
      <ListRow
        v-for="token in query.data.value"
        :key="token.id"
        :title="token.name"
        :details="describe(token)"
      >
        <AppButton @click="changing = token">Change</AppButton>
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
    <AppRightsDialog v-if="changing" :token="changing" @close="changing = undefined" />
    <CopyField label="Add this address to the app" :text="address" />
    <p class="text-sm text-muted">
      Apps call this a connector, a custom app or an MCP server. The app then brings you here to
      choose what it can use.
    </p>
    <details>
      <summary class="min-h-11 content-center">
        Use an access token if the app can't sign in
      </summary>
      <ConnectAiApp :address />
    </details>
  </PageSection>
</template>
