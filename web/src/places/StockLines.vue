<script setup lang="ts">
import { RouterLink } from "vue-router"

import type { Stock } from "@/api/types"

import { placeAddress } from "./address"
import { usePlaces } from "./queries"
import { describeStock } from "./tree"

const { workspaceId, seenFrom = undefined } = defineProps<{
  workspaceId: string
  stock: Stock[]
  /** The place whose page this is on. */
  seenFrom?: string
  /** Whether each line opens its place. */
  linked?: boolean
}>()

const { data: places } = usePlaces(workspaceId)
</script>

<template>
  <div v-if="places">
    <p v-for="(line, index) in stock" :key="index" class="wrap-anywhere">
      <RouterLink
        v-if="linked && line.place_id"
        :to="placeAddress(workspaceId, line.place_id)"
        class="text-accent underline"
      >
        {{ describeStock(places, line, seenFrom) }}
      </RouterLink>
      <template v-else>{{ describeStock(places, line, seenFrom) }}</template>
    </p>
  </div>
</template>
