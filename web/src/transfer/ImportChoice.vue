<script setup lang="ts">
import { computed, reactive } from "vue"

import type { ImportContents, Workspace } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"

import { countPhotos, countRecords, describeContents } from "./describe"
import { NEW, NONE, suggestDestination } from "./destinations"
import { useStartImport } from "./queries"

const { id, contents, workspaces } = defineProps<{
  id: string
  contents: ImportContents
  /** Those that the person can change. */
  workspaces: Workspace[]
}>()

const start = useStartImport(id)
const destinations = reactive(
  new Map(contents.workspaces.map((from) => [from.id, suggestDestination(from, workspaces)])),
)
const chosen = computed(() =>
  [...destinations]
    .filter(([, to]) => to !== NONE)
    .map(([from_id, to]) => ({ from_id, to_id: to === NEW ? null : to })),
)
</script>

<template>
  <ul>
    <li
      v-for="from in contents.workspaces"
      :key="from.id"
      class="flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-line py-3 last:border-0"
    >
      <div class="min-w-40 grow">
        <p class="truncate">{{ from.name }}</p>
        <p class="text-sm text-muted">{{ describeContents(from) }}</p>
      </div>
      <select
        :aria-label="`Import ${from.name} into`"
        :value="destinations.get(from.id)"
        class="h-11 max-w-full rounded-lg border border-line bg-page px-3"
        @change="destinations.set(from.id, ($event.target as HTMLSelectElement).value)"
      >
        <option v-for="own in workspaces" :key="own.id" :value="own.id">Into {{ own.name }}</option>
        <option :value="NEW">Into a new workspace</option>
        <option :value="NONE">Don't import</option>
      </select>
    </li>
  </ul>
  <div v-if="contents.refused_records > 0" role="alert">
    <p>{{ countRecords(contents.refused_records) }} in the file can't be imported:</p>
    <ul class="mt-1 list-inside list-disc text-sm text-muted">
      <li v-for="{ line, reason } in contents.problems" :key="line">
        Line {{ line }}: {{ reason }}
      </li>
      <li v-if="contents.refused_records > contents.problems.length">And more</li>
    </ul>
  </div>
  <p v-if="contents.missing_photos > 0" role="alert">
    {{ countPhotos(contents.missing_photos) }} of these are missing in the file.
  </p>
  <p class="text-sm text-muted">What you already have stays as it is, and isn't added again.</p>
  <AppButton
    v-if="chosen.length > 0"
    kind="primary"
    :pending="start.isPending.value"
    @click="start.mutate(chosen)"
  >
    Import
  </AppButton>
  <MutationStatus :mutation="start" />
</template>
