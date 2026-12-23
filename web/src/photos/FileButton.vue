<script setup lang="ts">
import AppIcon, { type IconName } from "@/components/AppIcon.vue"

import { PHOTO_TYPES } from "./upload"

defineProps<{ label: string; icon: IconName; /** Opens it at once. */ camera?: boolean }>()
const emit = defineEmits<{ choose: [files: File[]] }>()

function choose(event: Event) {
  const input = event.target as HTMLInputElement
  emit("choose", [...(input.files ?? [])])
  // Otherwise choosing the same photo again does nothing.
  input.value = ""
}
</script>

<template>
  <label
    class="flex min-h-11 cursor-pointer items-center gap-2 rounded-lg bg-raised px-4 font-medium outline-offset-2 outline-accent hover:bg-line has-focus-visible:outline-2"
  >
    <AppIcon :name="icon" />
    {{ label }}
    <input
      type="file"
      class="sr-only"
      :accept="PHOTO_TYPES.join()"
      :capture="camera ? 'environment' : undefined"
      :multiple="!camera"
      @change="choose"
    />
  </label>
</template>
