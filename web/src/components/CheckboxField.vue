<script setup lang="ts">
defineProps<{ label: string }>()
const model = defineModel<boolean>({ required: true })
</script>

<template>
  <label class="flex min-h-11 items-center gap-2">
    <input v-model="model" type="checkbox" class="size-5 shrink-0 accent-accent" />
    {{ label }}
  </label>
</template>
