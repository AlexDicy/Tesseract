<script setup lang="ts">
import { RouterLink } from "vue-router"

import type { Place } from "@/api/types"
import AppIcon from "@/components/AppIcon.vue"
import { useItemCounts } from "@/notes/queries"

import { placeAddress } from "./address"

const { workspaceId } = defineProps<{ workspaceId: string; places: Place[] }>()

const { data: counts } = useItemCounts(workspaceId)

function describeCount(placeId: string) {
  const count = counts.value?.get(placeId) ?? 0
  return count === 0 ? "No items" : count === 1 ? "1 item" : `${count.toLocaleString()} items`
}
</script>

<template>
  <ul aria-label="Places" class="-mx-4 divide-y divide-line">
    <li v-for="{ id, name } in places" :key="id">
      <RouterLink
        :to="placeAddress(workspaceId, id)"
        class="flex min-h-14 items-center gap-2 px-4 hover:bg-raised"
      >
        <span class="min-w-0 grow truncate">{{ name }}</span>
        <span v-if="counts" class="shrink-0 text-sm text-muted">{{ describeCount(id) }}</span>
        <AppIcon name="next" class="text-muted" />
      </RouterLink>
    </li>
  </ul>
</template>
