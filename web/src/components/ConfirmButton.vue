<script setup lang="ts">
import { useTemplateRef } from "vue"

import AppButton from "./AppButton.vue"

defineOptions({ inheritAttrs: false })
/** Asks before it does something that cannot be undone. */
defineProps<{ label: string; question: string; pending?: boolean }>()
const emit = defineEmits<{ confirm: [] }>()

const dialog = useTemplateRef("dialog")

function confirm() {
  dialog.value?.close()
  emit("confirm")
}
</script>

<template>
  <AppButton kind="danger" :pending v-bind="$attrs" @click="dialog?.showModal()">{{
    label
  }}</AppButton>
  <dialog
    ref="dialog"
    :aria-label="question"
    class="backdrop:bg-black/40 m-auto w-[min(24rem,calc(100vw-2rem))] rounded-xl border border-line bg-page p-5 text-ink"
  >
    <p>{{ question }}</p>
    <div class="mt-5 flex justify-end gap-2">
      <AppButton kind="quiet" @click="dialog?.close()">Cancel</AppButton>
      <AppButton kind="danger" @click="confirm">{{ label }}</AppButton>
    </div>
  </dialog>
</template>
