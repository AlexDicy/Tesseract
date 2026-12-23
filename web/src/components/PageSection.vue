<script setup lang="ts">
import { useId } from "vue"

defineProps<{ title: string }>()

const titleId = useId()
</script>

<template>
  <section :aria-labelledby="titleId" class="space-y-3">
    <h2 :id="titleId" class="font-semibold">{{ title }}</h2>
    <slot />
  </section>
</template>
