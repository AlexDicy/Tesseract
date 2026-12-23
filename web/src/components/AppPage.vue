<script setup lang="ts">
import { useGoBack } from "./go-back"
import IconButton from "./IconButton.vue"

defineProps<{ title: string }>()

const goBack = useGoBack()
</script>

<template>
  <div class="mx-auto max-w-2xl px-4 pb-10">
    <header class="-ml-2.5 flex h-16 items-center gap-1">
      <IconButton label="Back" icon="back" @click="goBack" />
      <h1 class="truncate text-lg font-semibold">{{ title }}</h1>
    </header>
    <main><slot /></main>
  </div>
</template>
