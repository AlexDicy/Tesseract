<script setup lang="ts">
import { RouterLink } from "vue-router"

import type { Stock } from "@/api/types"
import CountField from "@/components/CountField.vue"

import { placeAddress } from "./address"
import { usePlaces } from "./queries"
import { describePath } from "./tree"

const { workspaceId } = defineProps<{ workspaceId: string }>()
const model = defineModel<Stock[]>({ required: true })

const { data: places } = usePlaces(workspaceId)

const setCount = (index: number, count: number) =>
  (model.value = model.value.map((line, i) => (i === index ? { ...line, count } : line)))
</script>

<template>
  <ul v-if="places" class="space-y-2">
    <li v-for="({ count, place_id }, index) in model" :key="index" class="flex items-center gap-3">
      <CountField
        :model-value="count"
        label="How many"
        @update:model-value="setCount(index, $event)"
      />
      <RouterLink
        v-if="place_id"
        :to="placeAddress(workspaceId, place_id)"
        class="py-2 wrap-anywhere text-accent"
      >
        {{ describePath(places, place_id) }}
      </RouterLink>
      <span v-else class="text-muted">Place unknown</span>
    </li>
  </ul>
</template>
