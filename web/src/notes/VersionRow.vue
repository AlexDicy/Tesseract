<script setup lang="ts">
defineProps<{
  title: string
  version: { text: string; context?: string | null }
  /** One line for each place. */
  stock: string[]
}>()
</script>

<template>
  <li class="space-y-2 py-4 wrap-anywhere whitespace-pre-line">
    <h2 class="text-sm font-medium">{{ title }}</h2>
    <p>{{ version.text }}</p>
    <p v-for="line in stock" :key="line" class="text-sm">{{ line }}</p>
    <p v-if="version.context" class="text-sm text-muted">{{ version.context }}</p>
    <slot />
  </li>
</template>
