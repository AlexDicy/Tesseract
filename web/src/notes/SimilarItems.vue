<script setup lang="ts">
import type { Note } from "@/api/types"
import { afterTyping } from "@/components/after-typing"

import { useSimilarItems } from "./queries"
import SimilarList from "./SimilarList.vue"

const { name } = defineProps<{ name: string; disabled: boolean }>()
const emit = defineEmits<{ choose: [item: Note] }>()

const typedName = afterTyping(() => name)
const { data: items, isPlaceholderData } = useSimilarItems(typedName)
</script>

<template>
  <SimilarList
    v-if="typedName && items?.length"
    title="Closest things you own"
    action="Increase count"
    :notes="items"
    :outdated="isPlaceholderData"
    :disabled
    @choose="emit('choose', $event)"
  />
</template>
