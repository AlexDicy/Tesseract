<script setup lang="ts">
import type { Note } from "@/api/types"
import { afterTyping } from "@/components/after-typing"

import { useSimilarNotes } from "./queries"
import SimilarList from "./SimilarList.vue"

const { text } = defineProps<{ text: string; disabled: boolean }>()
const emit = defineEmits<{ choose: [note: Note] }>()

const typedText = afterTyping(() => text)
const { data: notes, isPlaceholderData } = useSimilarNotes(typedText)
</script>

<template>
  <SimilarList
    v-if="typedText && notes?.length"
    title="Already saved about this?"
    action="Update this note"
    :notes
    :outdated="isPlaceholderData"
    :disabled
    @choose="emit('choose', $event)"
  />
</template>
