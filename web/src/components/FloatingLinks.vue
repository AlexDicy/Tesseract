<script setup lang="ts">
import { RouterLink } from "vue-router"

import AppIcon from "./AppIcon.vue"

/** To add something. They stay in reach at the bottom of a long page. */
defineProps<{ links: { to: string; label: string }[] }>()
</script>

<template>
  <nav
    aria-label="New"
    class="sticky bottom-[calc(1.25rem+env(safe-area-inset-bottom))] mt-6 ml-auto flex w-fit gap-2"
  >
    <RouterLink
      v-for="{ to, label } in links"
      :key="to"
      :to
      class="flex h-13 items-center gap-2 rounded-full bg-ink pr-6 pl-5 font-medium text-page shadow-lg"
    >
      <AppIcon name="plus" />
      {{ label }}
    </RouterLink>
  </nav>
</template>
