<script setup lang="ts">
import { computed } from "vue"

import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { useUnsentNote } from "@/offline/queries"
import PhotoCodes from "@/photos/PhotoCodes.vue"
import PhotoTile from "@/photos/PhotoTile.vue"
import StockLines from "@/places/StockLines.vue"
import { canEdit } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import NoteEditor from "./NoteEditor.vue"
import NoteMenu from "./NoteMenu.vue"
import { useNote } from "./queries"

const { workspaceId, noteId } = defineProps<{ workspaceId: string; noteId: string }>()

const { data: workspaces } = useWorkspaces()
const workspace = computed(() => workspaces.value?.find(({ id }) => id === workspaceId))
const isEditable = computed(() => workspace.value && canEdit(workspace.value))
const query = useNote(workspaceId, noteId)
const { data: unsent } = useUnsentNote(noteId)
</script>

<template>
  <AppPage
    :title="query.data.value?.stock.length ? 'Item' : 'Note'"
    :details="workspaces && workspaces.length > 1 ? workspace?.name : undefined"
  >
    <!-- Its actions need what is on the server. -->
    <template v-if="query.data.value && isEditable && !unsent" #actions>
      <NoteMenu :note="query.data.value" />
    </template>

    <QueryStatus v-if="!query.data.value" :query />
    <NoteEditor v-else-if="isEditable" :note="query.data.value" :workspace-id="workspaceId" />
    <template v-else>
      <ul class="mb-4 flex flex-wrap gap-2 empty:hidden">
        <PhotoTile
          v-for="id in query.data.value.photo_ids"
          :id
          :key="id"
          :workspace-id="workspaceId"
        />
      </ul>
      <p class="text-lg wrap-anywhere whitespace-pre-line">{{ query.data.value.text }}</p>
      <StockLines
        v-if="query.data.value.stock.length > 0"
        :stock="query.data.value.stock"
        :workspace-id="workspaceId"
        linked
        class="mt-3"
      />
      <p class="mt-3 wrap-anywhere whitespace-pre-line text-muted">
        {{ query.data.value.context }}
      </p>
    </template>
    <PhotoCodes
      v-if="query.data.value?.photo_ids.length"
      :note="query.data.value"
      :can-remove="isEditable"
      class="mt-8"
    />
  </AppPage>
</template>
