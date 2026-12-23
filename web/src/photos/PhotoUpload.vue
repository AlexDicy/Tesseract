<script setup lang="ts">
import { useMutation } from "@tanstack/vue-query"
import { useObjectUrl } from "@vueuse/core"
import { onUnmounted, ref } from "vue"

import AppButton from "@/components/AppButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"

import { uploadPhoto } from "./upload"

const { workspaceId, id, file } = defineProps<{ workspaceId: string; id: string; file: File }>()
const emit = defineEmits<{ uploaded: [placeId?: string]; cancel: [] }>()

const preview = useObjectUrl(() => file)
const progress = ref(0)
const aborter = new AbortController()
const upload = useMutation({
  mutationFn: () =>
    uploadPhoto({
      workspaceId,
      id,
      file,
      signal: aborter.signal,
      onProgress: (share) => (progress.value = share),
    }),
  onSuccess: (placeId) => emit("uploaded", placeId),
})
onUnmounted(() => aborter.abort())
upload.mutate()
</script>

<template>
  <li class="flex w-full items-center gap-3">
    <img :src="preview" alt="" class="size-24 rounded-lg object-cover opacity-50" />
    <div class="min-w-0 grow space-y-2">
      <progress
        v-if="upload.isPending.value"
        :value="progress"
        :aria-label="`Uploading ${file.name}`"
        class="block h-1.5 w-full appearance-none overflow-hidden rounded-full bg-line [&::-moz-progress-bar]:bg-accent [&::-webkit-progress-bar]:bg-line [&::-webkit-progress-value]:bg-accent"
      />
      <MutationStatus :mutation="upload" />
      <div class="flex gap-2">
        <AppButton v-if="upload.isError.value" @click="upload.mutate()">Try again</AppButton>
        <AppButton kind="quiet" @click="emit('cancel')">Cancel</AppButton>
      </div>
    </div>
  </li>
</template>
