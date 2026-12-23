<script setup lang="ts">
import AppIcon, { type IconName } from "./AppIcon.vue"

defineProps<{
  label: string
  icon: IconName
  /** Types of files, such as `image/jpeg`. */
  types: string[]
  multiple?: boolean
  /** Opens it at once. */
  camera?: boolean
}>()
const emit = defineEmits<{ choose: [files: File[]] }>()

function choose(event: Event) {
  const input = event.target as HTMLInputElement
  emit("choose", [...(input.files ?? [])])
  // Otherwise choosing the same file again does nothing.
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
      :accept="types.join()"
      :capture="camera ? 'environment' : undefined"
      :multiple
      @change="choose"
    />
  </label>
</template>
