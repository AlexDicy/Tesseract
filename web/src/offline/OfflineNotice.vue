<script setup lang="ts">
import AppIcon from "@/components/AppIcon.vue"

import { useConnected } from "./connection"

const connected = useConnected()
</script>

<template>
  <div role="status">
    <p
      v-if="!connected"
      class="flex items-center justify-center gap-2 bg-warning-surface px-4 py-2 text-sm font-medium text-warning"
    >
      <AppIcon name="warning" />
      Offline mode
    </p>
  </div>
</template>
