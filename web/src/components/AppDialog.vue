<script setup lang="ts">
import { useTemplateRef, watchPostEffect } from "vue"

defineProps<{ label: string; wide?: boolean }>()
const isOpen = defineModel<boolean>("open", { required: true })
const dialog = useTemplateRef("dialog")

watchPostEffect(() => (isOpen.value ? dialog.value?.showModal() : dialog.value?.close()))
</script>

<template>
  <dialog
    ref="dialog"
    :aria-label="label"
    :class="wide ? 'w-[min(56rem,calc(100vw-2rem))]' : 'w-[min(24rem,calc(100vw-2rem))]'"
    class="backdrop:bg-black/40 m-auto rounded-xl border border-line bg-page p-5 text-ink"
    @close="isOpen = false"
  >
    <slot />
  </dialog>
</template>
