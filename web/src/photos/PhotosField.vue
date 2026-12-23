<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, ref, watchEffect } from "vue"

import FileButton from "./FileButton.vue"
import PhotoTile from "./PhotoTile.vue"
import PhotoUpload from "./PhotoUpload.vue"
import { MAX_PHOTOS } from "./upload"

defineProps<{ workspaceId: string }>()
/** The ids of the photos that have arrived. */
const model = defineModel<string[]>({ required: true })
const isUploading = defineModel<boolean>("uploading", { default: false })
/** With the id of the place where a photo was taken. */
const emit = defineEmits<{ recognize: [placeId: string] }>()

const uploads = ref<{ id: string; file: File }[]>([])
const free = computed(() => MAX_PHOTOS - model.value.length - uploads.value.length)
watchEffect(() => (isUploading.value = uploads.value.length > 0))

const add = (files: File[]) =>
  uploads.value.push(...files.slice(0, free.value).map((file) => ({ id: uuidv7(), file })))
const forget = (id: string) => (uploads.value = uploads.value.filter((upload) => upload.id !== id))

function finish(id: string, placeId?: string) {
  forget(id)
  model.value = [...model.value, id]
  if (placeId) emit("recognize", placeId)
}
</script>

<template>
  <div role="group" aria-label="Photos" class="space-y-3">
    <ul v-if="model.length + uploads.length > 0" class="flex flex-wrap gap-2">
      <PhotoTile
        v-for="id in model"
        :id
        :key="id"
        :workspace-id="workspaceId"
        can-remove
        @remove="model = model.filter((other) => other !== id)"
      />
      <PhotoUpload
        v-for="{ id, file } in uploads"
        :id
        :key="id"
        :file
        :workspace-id="workspaceId"
        @uploaded="finish(id, $event)"
        @cancel="forget(id)"
      />
    </ul>
    <div v-if="free > 0" class="flex flex-wrap gap-2">
      <!-- Other devices would only open the same dialog twice. -->
      <FileButton
        label="Take a photo"
        icon="camera"
        camera
        class="hidden pointer-coarse:flex"
        @choose="add"
      />
      <FileButton label="Choose photos" icon="photo" @choose="add" />
    </div>
  </div>
</template>
