<script setup lang="ts">
import AppIcon from "@/components/AppIcon.vue"

defineProps<{ title: string }>()
</script>

<template>
  <main class="mx-auto flex min-h-dvh max-w-sm flex-col justify-center gap-6 px-6 pt-10 pb-24">
    <header class="space-y-3">
      <AppIcon name="tesseract" class="size-10 stroke-1" />
      <h1 class="text-2xl font-semibold wrap-anywhere">{{ title }}</h1>
    </header>
    <slot />
  </main>
</template>
