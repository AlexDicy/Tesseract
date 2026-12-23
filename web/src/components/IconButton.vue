<script setup lang="ts">
import { RouterLink, type RouterLinkProps } from "vue-router"

import AppIcon, { type IconName } from "./AppIcon.vue"

defineProps<{ label: string; icon: IconName; to?: RouterLinkProps["to"] }>()
</script>

<template>
  <component
    :is="to ? RouterLink : 'button'"
    v-bind="to ? { to } : { type: 'button' }"
    :aria-label="label"
    :title="label"
    class="grid size-11 place-items-center rounded-full text-muted hover:bg-raised hover:text-ink"
  >
    <AppIcon :name="icon" />
  </component>
</template>
