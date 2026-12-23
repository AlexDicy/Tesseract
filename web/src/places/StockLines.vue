<script setup lang="ts">
import type { Stock } from "@/api/types"

import { usePlaces } from "./queries"
import { describeStock } from "./tree"

const { workspaceId } = defineProps<{ workspaceId: string; stock: Stock[] }>()

const { data: places } = usePlaces(workspaceId)
</script>

<template>
  <div v-if="places">
    <p v-for="(line, index) in stock" :key="index" class="wrap-anywhere">
      {{ describeStock(places, line) }}
    </p>
  </div>
</template>
