<script setup lang="ts">
import { RouterLink } from "vue-router"

import AppIcon from "@/components/AppIcon.vue"

import type { Shared } from "./inbox"
import { useSharedList } from "./queries"

const { data: list } = useSharedList()

const titleOf = ({ text, context, photos }: Shared) =>
  text || context || (photos.length === 1 ? "A photo" : `${photos.length} photos`)
</script>

<template>
  <section v-if="list && list.length > 0" aria-label="Shared, not saved yet" class="mt-6">
    <h2 class="text-sm text-muted">Shared, not saved yet</h2>
    <ul class="-mx-4 divide-y divide-line">
      <li v-for="shared in list" :key="shared.id">
        <RouterLink
          :to="`/shared/${shared.id}`"
          class="flex min-h-14 items-center gap-3 px-4 py-2 hover:bg-raised"
        >
          <span class="grow truncate">{{ titleOf(shared) }}</span>
          <AppIcon name="next" />
        </RouterLink>
      </li>
    </ul>
  </section>
</template>
