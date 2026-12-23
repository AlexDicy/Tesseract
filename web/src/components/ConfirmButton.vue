<script setup lang="ts">
import { ref } from "vue"

import AppButton from "./AppButton.vue"
import AppDialog from "./AppDialog.vue"

defineOptions({ inheritAttrs: false })
/** Asks before it does something that cannot be undone. */
defineProps<{ label: string; question: string; pending?: boolean }>()
const emit = defineEmits<{ confirm: [] }>()

const isAsking = ref(false)

function confirm() {
  isAsking.value = false
  emit("confirm")
}
</script>

<template>
  <AppButton kind="danger" :pending v-bind="$attrs" @click="isAsking = true">{{ label }}</AppButton>
  <AppDialog v-model:open="isAsking" :label="question">
    <p>{{ question }}</p>
    <div class="mt-5 flex justify-end gap-2">
      <AppButton kind="quiet" @click="isAsking = false">Cancel</AppButton>
      <AppButton kind="danger" @click="confirm">{{ label }}</AppButton>
    </div>
  </AppDialog>
</template>
