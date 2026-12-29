<script setup lang="ts">
import { computed, ref, watch } from "vue"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import { useConnected } from "@/offline/connection"

import NoteList from "./NoteList.vue"

const { records, close, question } = defineProps<{
  /** Best first. */
  records: Note[]
  /** How many of the first ones are close to the question. */
  close: number
  question: string
  showWorkspace: boolean
}>()

const connected = useConnected()
const isWhole = ref(false)
watch(
  () => question,
  () => (isWhole.value = false),
)
const shown = computed(() => (isWhole.value ? records : records.slice(0, close)))
</script>

<template>
  <NoteList v-if="shown.length > 0" :notes="shown" :show-workspace="showWorkspace" />
  <p v-else-if="connected" class="py-2">Nothing here seems to match.</p>
  <p v-else class="py-2">
    Nothing here has these words. Tesseract can only search by meaning when there is a connection.
  </p>
  <AppButton v-if="shown.length < records.length" class="mt-4 w-full" @click="isWhole = true">
    Show less likely matches
  </AppButton>
</template>
