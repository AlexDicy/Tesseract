<script setup lang="ts">
import { ref } from "vue"

import AppButton, { type ButtonKind } from "./AppButton.vue"
import AppDialog from "./AppDialog.vue"

defineOptions({ inheritAttrs: false })
/** Asks before it does something that cannot be undone. */
const { answer = undefined, kind = "danger" } = defineProps<{
  label: string
  question: string
  /** The button that confirms, if it needs other words. */
  answer?: string
  kind?: ButtonKind
  pending?: boolean
}>()
const emit = defineEmits<{ confirm: [] }>()

const isAsking = ref(false)

function confirm() {
  isAsking.value = false
  emit("confirm")
}
</script>

<template>
  <AppButton :kind :pending v-bind="$attrs" @click="isAsking = true">{{ label }}</AppButton>
  <AppDialog v-model:open="isAsking" :label="question">
    <p>{{ question }}</p>
    <div class="mt-5 flex justify-end gap-2">
      <AppButton kind="quiet" @click="isAsking = false">Cancel</AppButton>
      <AppButton :kind @click="confirm">{{ answer ?? label }}</AppButton>
    </div>
  </AppDialog>
</template>
