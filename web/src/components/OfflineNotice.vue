<script setup lang="ts">
import { useOnline } from "@vueuse/core"

const isOnline = useOnline()
</script>

<template>
  <div role="status">
    <p v-if="!isOnline" class="bg-raised px-4 py-2 text-center text-sm">
      You're offline. Tesseract continues when the connection is back.
    </p>
  </div>
</template>
