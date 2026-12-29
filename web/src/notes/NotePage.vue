<script setup lang="ts">
import { computed } from "vue"

import AppPage from "@/components/AppPage.vue"
import IconButton from "@/components/IconButton.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { useUnsentNote } from "@/offline/queries"
import { canEdit } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import { editorOf } from "./address"
import NoteEditor from "./NoteEditor.vue"
import NoteMenu from "./NoteMenu.vue"
import NoteView from "./NoteView.vue"
import { useNote } from "./queries"

const { workspaceId, noteId, editing } = defineProps<{
  workspaceId: string
  noteId: string
  editing?: boolean
}>()

const { data: workspaces } = useWorkspaces()
const workspace = computed(() => workspaces.value?.find(({ id }) => id === workspaceId))
const isEditable = computed(() => Boolean(workspace.value && canEdit(workspace.value)))
const isEditing = computed(() => editing && isEditable.value)
const query = useNote(workspaceId, noteId)
const { data: unsent } = useUnsentNote(noteId)

const title = computed(() => {
  const isItem = Boolean(query.data.value?.stock.length)
  if (isEditing.value) return isItem ? "Edit item" : "Edit note"
  return isItem ? "Item" : "Note"
})
</script>

<template>
  <AppPage :title :details="workspaces && workspaces.length > 1 ? workspace?.name : undefined">
    <template v-if="query.data.value && isEditable && !editing" #actions>
      <IconButton label="Edit" icon="edit" :to="editorOf(query.data.value)" />
      <!-- Its actions need what is on the server. -->
      <NoteMenu v-if="!unsent" :note="query.data.value" />
    </template>

    <QueryStatus v-if="!query.data.value" :query />
    <NoteEditor v-else-if="isEditing" :note="query.data.value" :workspace-id="workspaceId" />
    <NoteView v-else :note="query.data.value" :editable="isEditable" />
  </AppPage>
</template>
