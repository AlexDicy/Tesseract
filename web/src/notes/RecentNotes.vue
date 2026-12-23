<script setup lang="ts">
import AppButton from "@/components/AppButton.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import NoteList from "./NoteList.vue"
import { useRecentNotes } from "./queries"

const { workspaceId, placeId = undefined } = defineProps<{
  workspaceId: string
  /** Only the items in this place. */
  placeId?: string
}>()

const recent = useRecentNotes(workspaceId, placeId)
</script>

<template>
  <template v-if="recent.data.value">
    <NoteList :notes="recent.data.value" :seen-from="placeId" />
    <AppButton
      v-if="recent.hasNextPage.value"
      class="mt-4 w-full"
      :pending="recent.isFetchingNextPage.value"
      @click="recent.fetchNextPage()"
    >
      Show older {{ placeId ? "items" : "notes" }}
    </AppButton>
    <!-- For when there are none. -->
    <slot v-if="recent.data.value.length === 0" />
  </template>
  <QueryStatus v-else :query="recent" />
</template>
