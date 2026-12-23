<script setup lang="ts">
defineProps<{ title: string; details?: string }>()
</script>

<template>
  <li class="flex min-h-16 items-center gap-3 border-b border-line py-2 last:border-0">
    <div class="min-w-0 grow">
      <p class="truncate">{{ title }}</p>
      <p v-if="details" class="text-sm text-muted">{{ details }}</p>
    </div>
    <slot />
  </li>
</template>
