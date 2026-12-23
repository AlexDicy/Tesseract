<script setup lang="ts">
import { computed } from "vue"

import AppButton from "@/components/AppButton.vue"
import AppPage from "@/components/AppPage.vue"
import { formatDayAndTime } from "@/components/dates"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { usePlaces } from "@/places/queries"
import { describePastStock, describeStock } from "@/places/tree"

import { useDraft } from "./drafts"
import { useNote, useRestoreVersion, useVersions } from "./queries"
import VersionRow from "./VersionRow.vue"

const { workspaceId, noteId } = defineProps<{ workspaceId: string; noteId: string }>()

const note = useNote(workspaceId, noteId)
const versions = useVersions(workspaceId, noteId)
const { data: places } = usePlaces(workspaceId)
const restore = useRestoreVersion(workspaceId, noteId)
const draft = useDraft(workspaceId, noteId)
const goBack = useGoBack()

const isItem = computed(() => note.data.value && note.data.value.stock.length > 0)
const stockNow = computed(() => {
  const known = places.value
  return known ? note.data.value?.stock.map((line) => describeStock(known, line)) : undefined
})
</script>

<template>
  <AppPage title="Earlier versions">
    <template v-if="note.data.value && versions.data.value">
      <p v-if="versions.data.value.length === 0">
        There are none yet. When you change {{ isItem ? "this item" : "this note" }}, what it says
        now is kept here.
      </p>
      <template v-else>
        <p class="text-sm text-muted">
          Restoring one keeps what is there now as another version.
          <template v-if="note.data.value.photo_ids.length > 0">Photos stay as they are.</template>
        </p>
        <p v-if="draft" class="mt-3">Save or discard your changes first.</p>
        <MutationStatus :mutation="restore" class="mt-3" />
        <ol class="mt-3 divide-y divide-line">
          <VersionRow title="Now" :version="note.data.value" :stock="stockNow ?? []" />
          <VersionRow
            v-for="version in versions.data.value"
            :key="version.id"
            :title="formatDayAndTime(version.saved_at)"
            :version
            :stock="version.stock.map(describePastStock)"
          >
            <AppButton
              v-if="!draft"
              :pending="restore.isPending.value"
              @click="restore.mutate(version.id, { onSuccess: goBack })"
            >
              Restore this version
            </AppButton>
          </VersionRow>
        </ol>
      </template>
    </template>
    <QueryStatus v-else :query="note.data.value ? versions : note" />
  </AppPage>
</template>
