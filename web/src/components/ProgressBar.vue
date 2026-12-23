<script setup lang="ts">
defineProps<{ label: string; /** Between 0 and 1. */ value: number }>()
</script>

<template>
  <progress
    :value
    :aria-label="label"
    class="block h-1.5 w-full appearance-none overflow-hidden rounded-full bg-line [&::-moz-progress-bar]:bg-accent [&::-webkit-progress-bar]:bg-line [&::-webkit-progress-value]:bg-accent"
  />
</template>
