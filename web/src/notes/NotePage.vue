<script setup lang="ts">
import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { canEdit, useWorkspace } from "@/workspaces/current-workspace"

import NoteEditor from "./NoteEditor.vue"
import { useNote } from "./queries"

const { noteId } = defineProps<{ noteId: string }>()

const workspace = useWorkspace()
const query = useNote(workspace.value.id, noteId)
</script>

<template>
  <AppPage title="Note">
    <QueryStatus v-if="!query.data.value" :query />
    <NoteEditor
      v-else-if="canEdit(workspace)"
      :note="query.data.value"
      :workspace-id="workspace.id"
    />
    <template v-else>
      <p class="text-lg wrap-anywhere whitespace-pre-line">{{ query.data.value.text }}</p>
      <p class="mt-3 wrap-anywhere whitespace-pre-line text-muted">
        {{ query.data.value.context }}
      </p>
    </template>
  </AppPage>
</template>
