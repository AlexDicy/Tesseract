<script setup lang="ts">
import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import PhotoTile from "@/photos/PhotoTile.vue"
import StockLines from "@/places/StockLines.vue"
import { canEdit, useWorkspace } from "@/workspaces/current-workspace"

import NoteEditor from "./NoteEditor.vue"
import { useNote } from "./queries"

const { noteId } = defineProps<{ noteId: string }>()

const workspace = useWorkspace()
const query = useNote(workspace.value.id, noteId)
</script>

<template>
  <AppPage :title="query.data.value?.stock.length ? 'Item' : 'Note'">
    <QueryStatus v-if="!query.data.value" :query />
    <NoteEditor
      v-else-if="canEdit(workspace)"
      :note="query.data.value"
      :workspace-id="workspace.id"
    />
    <template v-else>
      <ul class="mb-4 flex flex-wrap gap-2 empty:hidden">
        <PhotoTile
          v-for="id in query.data.value.photo_ids"
          :id
          :key="id"
          :workspace-id="workspace.id"
        />
      </ul>
      <p class="text-lg wrap-anywhere whitespace-pre-line">{{ query.data.value.text }}</p>
      <StockLines
        v-if="query.data.value.stock.length > 0"
        :stock="query.data.value.stock"
        :workspace-id="workspace.id"
        class="mt-3"
      />
      <p class="mt-3 wrap-anywhere whitespace-pre-line text-muted">
        {{ query.data.value.context }}
      </p>
    </template>
  </AppPage>
</template>
