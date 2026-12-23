<script setup lang="ts">
import { ref } from "vue"
import { RouterLink } from "vue-router"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { addressOf } from "@/notes/address"
import { useWorkspaces } from "@/workspaces/queries"

import { useTrash } from "./queries"
import TrashedNote from "./TrashedNote.vue"

const trash = useTrash()
const { data: workspaces } = useWorkspaces()
const restored = ref<Note>()

/** Only if there are several. */
const workspaceNameOf = ({ workspace_id }: Note) =>
  workspaces.value && workspaces.value.length > 1
    ? workspaces.value.find(({ id }) => id === workspace_id)?.name
    : undefined
</script>

<template>
  <AppPage title="Trash">
    <p class="text-sm text-muted">Notes and items stay here for 30 days after you delete them.</p>
    <p v-if="restored" role="status" class="mt-4 flex gap-2">
      <span class="truncate">Restored “{{ restored.text }}”</span>
      <RouterLink :to="addressOf(restored)" class="shrink-0 text-accent underline">Open</RouterLink>
    </p>
    <template v-if="trash.data.value">
      <ul class="mt-2 divide-y divide-line">
        <TrashedNote
          v-for="note in trash.data.value"
          :key="note.id"
          :note
          :workspace-name="workspaceNameOf(note)"
          @restored="restored = $event"
        />
      </ul>
      <AppButton
        v-if="trash.hasNextPage.value"
        class="mt-4 w-full"
        :pending="trash.isFetchingNextPage.value"
        @click="trash.fetchNextPage()"
      >
        Show older
      </AppButton>
      <p v-if="trash.data.value.length === 0" class="mt-4">The trash is empty.</p>
    </template>
    <QueryStatus v-else :query="trash" class="mt-4" />
  </AppPage>
</template>
