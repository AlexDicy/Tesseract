<script setup lang="ts">
import { useClipboard } from "@vueuse/core"
import { useId } from "vue"

import AppButton from "./AppButton.vue"

const { text } = defineProps<{ label: string; text: string }>()

const id = useId()
const { copy, copied, isSupported } = useClipboard({ source: () => text })
</script>

<template>
  <div class="space-y-2">
    <p :id class="text-sm text-muted">{{ label }}</p>
    <code
      :aria-labelledby="id"
      role="group"
      class="block rounded-lg bg-raised p-3 text-sm break-all select-all"
      >{{ text }}</code
    >
    <AppButton v-if="isSupported" @click="copy()">{{ copied ? "Copied" : "Copy" }}</AppButton>
  </div>
</template>
