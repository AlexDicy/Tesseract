<script setup lang="ts">
import { RouterLink } from "vue-router"

import type { Note } from "@/api/types"
import { formatDay } from "@/components/dates"
import { useUnsentNotes } from "@/offline/queries"
import { useWorkspaces } from "@/workspaces/queries"

import { addressOf } from "./address"
import { hasDraft } from "./drafts"
import NoteSummary from "./NoteSummary.vue"

const { showWorkspace, seenFrom = undefined } = defineProps<{
  notes: Note[]
  showWorkspace?: boolean
  /** The place whose page this is on. */
  seenFrom?: string
}>()

const { data: workspaces } = useWorkspaces()
const { data: unsent } = useUnsentNotes()

/** Items say where they are instead of when they were saved. */
const detailsOf = (note: Note) =>
  [
    showWorkspace && workspaces.value?.find(({ id }) => id === note.workspace_id)?.name,
    note.stock.length === 0 && formatDay(note.created_at),
    unsent.value?.some(({ id, problem }) => id === note.id && !problem) && "Not sent yet",
    hasDraft(note) && "Unsaved changes",
  ]
    .filter(Boolean)
    .join(" · ")
</script>

<template>
  <ul class="-mx-4 divide-y divide-line">
    <li v-for="note in notes" :key="addressOf(note)">
      <RouterLink :to="addressOf(note)" class="block px-4 py-4 hover:bg-raised">
        <NoteSummary :note :details="detailsOf(note)" :seen-from="seenFrom" />
      </RouterLink>
    </li>
  </ul>
</template>
