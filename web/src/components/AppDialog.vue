<script setup lang="ts">
import { useTemplateRef, watch } from "vue"

defineProps<{ label: string }>()
const isOpen = defineModel<boolean>("open", { required: true })
const dialog = useTemplateRef("dialog")

watch(isOpen, (open) => (open ? dialog.value?.showModal() : dialog.value?.close()))
</script>

<template>
  <dialog
    ref="dialog"
    :aria-label="label"
    class="backdrop:bg-black/40 m-auto w-[min(24rem,calc(100vw-2rem))] rounded-xl border border-line bg-page p-5 text-ink"
    @close="isOpen = false"
  >
    <slot />
  </dialog>
</template>
