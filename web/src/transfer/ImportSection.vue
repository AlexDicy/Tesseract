<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed } from "vue"

import { describeError } from "@/api/errors"
import AppButton from "@/components/AppButton.vue"
import FileButton from "@/components/FileButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import ProgressBar from "@/components/ProgressBar.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { canEdit } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import ImportChoice from "./ImportChoice.vue"
import ImportProgress from "./ImportProgress.vue"
import { useDeleteImport, useImport, useRefreshImport, useRetryImport } from "./queries"
import { startUpload, stopUpload, upload } from "./upload"

const TYPES = [".zip", "application/zip"]

const query = useImport()
const refresh = useRefreshImport()
const retry = useRetryImport()
const remove = useDeleteImport()
const { data: workspaces } = useWorkspaces()

const data = computed(() => query.data.value)
const editable = computed(() => workspaces.value?.filter(canEdit))
/** An upload that this page doesn't know, such as after it was closed. */
const interrupted = computed(() => (data.value?.status === "uploading" ? data.value : undefined))
const canChoose = computed(
  () =>
    !data.value || ["uploading", "unreadable", "newer_version", "done"].includes(data.value.status),
)

function choose([file]: File[]) {
  if (!file) return
  const { id, file_name, size } = interrupted.value ?? {}
  const isSame = file.name === file_name && file.size === size
  void startUpload(id && isSame ? id : uuidv7(), file, refresh)
}

function cancel(id: string) {
  stopUpload()
  remove.mutate(id)
}
</script>

<template>
  <PageSection title="Import">
    <p>Add everything from an export to your workspaces.</p>
    <template v-if="upload">
      <p v-if="upload.error" role="alert" class="text-danger">{{ describeError(upload.error) }}</p>
      <template v-else>
        <p role="status">
          {{
            upload.isWaiting
              ? "The connection failed. Trying again…"
              : `Uploading ${upload.file.name}… ${Math.floor(upload.progress * 100)}%`
          }}
        </p>
        <ProgressBar :label="`Uploading ${upload.file.name}`" :value="upload.progress" />
        <p class="text-sm text-muted">Keep Tesseract open until the upload has finished.</p>
      </template>
      <div class="flex flex-wrap gap-2">
        <AppButton v-if="upload.error" @click="startUpload(upload.id, upload.file, refresh)">
          Try again
        </AppButton>
        <AppButton kind="quiet" @click="cancel(upload.id)">Cancel</AppButton>
      </div>
    </template>
    <QueryStatus v-else-if="data === undefined" :query />
    <template v-else>
      <p v-if="interrupted">
        The upload of {{ interrupted.file_name }} stopped at
        {{ Math.floor((interrupted.received / interrupted.size) * 100) }}%. Choose the same file to
        continue.
      </p>
      <p v-else-if="data?.status === 'unreadable'" role="alert" class="text-danger">
        {{ data.file_name }} isn't an export from Tesseract, or it's damaged. If the download broke
        off, download it again.
      </p>
      <p v-else-if="data?.status === 'newer_version'" role="alert" class="text-danger">
        {{ data.file_name }} is from a newer version of Tesseract. Update this one first.
      </p>
      <p v-else-if="data?.status === 'checking'" role="status">Checking {{ data.file_name }}…</p>
      <ImportChoice
        v-else-if="data?.status === 'ready' && data.contents && editable"
        :id="data.id"
        :key="data.id"
        :contents="data.contents"
        :workspaces="editable"
      />
      <!-- Without contents, it has already stopped while it was checked. -->
      <p v-else-if="data?.status === 'stopped' && !data.contents" role="alert" class="text-danger">
        {{ data.file_name }} couldn't be checked. Nothing was imported.
      </p>
      <ImportProgress v-else-if="data && data.status !== 'ready'" :data />
      <div class="flex flex-wrap gap-2">
        <AppButton
          v-if="data?.status === 'stopped'"
          :pending="retry.isPending.value"
          @click="retry.mutate(data.id)"
        >
          Try again
        </AppButton>
        <FileButton
          v-if="canChoose"
          label="Choose a file"
          icon="plus"
          :types="TYPES"
          @choose="choose"
        />
        <AppButton
          v-if="data && (!canChoose || interrupted)"
          kind="quiet"
          :pending="remove.isPending.value"
          @click="remove.mutate(data.id)"
        >
          {{ data.status === "importing" ? "Stop" : "Cancel" }}
        </AppButton>
      </div>
    </template>
    <MutationStatus :mutation="retry" />
    <MutationStatus :mutation="remove" />
  </PageSection>
</template>
