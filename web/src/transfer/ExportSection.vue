<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, ref } from "vue"

import AppButton from "@/components/AppButton.vue"
import CheckboxField from "@/components/CheckboxField.vue"
import { formatDay } from "@/components/dates"
import ListRow from "@/components/ListRow.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { useWorkspaces } from "@/workspaces/queries"

import { countPhotos, describeContents, formatSize } from "./describe"
import { useDeleteExport, useExport, useStartExport } from "./queries"

const query = useExport()
const { data: workspaces } = useWorkspaces()
const start = useStartExport()
const remove = useDeleteExport()

const file = computed(() => query.data.value)
const left = ref<string[]>([])
const chosen = computed(() =>
  (workspaces.value ?? []).map(({ id }) => id).filter((id) => !left.value.includes(id)),
)
/** Stays the same if the person tries again, so that only one is prepared. */
const newExport = computed(() => ({ id: uuidv7(), workspace_ids: chosen.value }))

const toggle = (id: string, isChosen: boolean) =>
  (left.value = isChosen ? left.value.filter((other) => other !== id) : [...left.value, id])

const contents = computed(() => file.value && describeContents(file.value))
</script>

<template>
  <PageSection title="Export">
    <p>Get your notes, items, places and photos as one ZIP file, to keep or to import elsewhere.</p>
    <p class="text-sm text-muted">
      The file isn't encrypted: anyone who has it can read everything in it, and photos may say
      where they were taken. Keep it somewhere safe. The trash isn't included.
    </p>
    <QueryStatus v-if="query.data.value === undefined" :query />
    <template v-else-if="file?.status === 'preparing'">
      <p role="status">Preparing the file… {{ contents }}</p>
      <AppButton kind="quiet" :pending="remove.isPending.value" @click="remove.mutate(file.id)">
        Cancel
      </AppButton>
    </template>
    <template v-else-if="file?.status === 'ready'">
      <ul>
        <ListRow
          :title="file.file_name"
          :details="`${formatSize(file.size)}, ${contents}. Kept until ${formatDay(file.expires_at)}`"
        />
      </ul>
      <p v-if="file.missing_photos > 0" role="alert">
        {{ countPhotos(file.missing_photos) }} couldn't be added, because the server doesn't have
        the files any more.
      </p>
      <div class="flex flex-wrap gap-2">
        <AppButton kind="primary" :download="`/api/export/${file.id}/file`">Download</AppButton>
        <AppButton kind="danger" :pending="remove.isPending.value" @click="remove.mutate(file.id)">
          Delete the file
        </AppButton>
      </div>
      <p class="text-sm text-muted">
        If the download breaks off, continue it in your browser's list of downloads.
      </p>
    </template>
    <template v-else>
      <p v-if="file?.status === 'failed'" role="alert" class="text-danger">
        The file couldn't be prepared. Try again later.
      </p>
      <fieldset v-if="workspaces && workspaces.length > 1">
        <legend class="text-sm text-muted">Workspaces</legend>
        <CheckboxField
          v-for="{ id, name } in workspaces"
          :key="id"
          :label="name"
          :model-value="chosen.includes(id)"
          @update:model-value="toggle(id, $event)"
        />
      </fieldset>
      <p v-if="workspaces && chosen.length === 0" role="alert" class="text-danger">
        Choose at least one.
      </p>
      <AppButton
        v-else
        :pending="!workspaces || start.isPending.value"
        @click="start.mutate(newExport)"
      >
        Prepare the file
      </AppButton>
    </template>
    <MutationStatus :mutation="start" />
    <MutationStatus :mutation="remove" />
  </PageSection>
</template>
