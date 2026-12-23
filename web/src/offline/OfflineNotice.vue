<script setup lang="ts">
import { computed } from "vue"

import { formatDayAndTime } from "@/components/dates"

import { useConnected } from "./connection"
import { useCopyTime } from "./queries"

const connected = useConnected()
const { data: copyTime } = useCopyTime(computed(() => !connected.value))
</script>

<template>
  <div role="status">
    <p v-if="!connected" class="bg-raised px-4 py-2 text-center text-sm">
      <template v-if="copyTime">
        No connection. You see everything as of {{ formatDayAndTime(copyTime) }}. What you save is
        sent later.
      </template>
      <template v-else>No connection. Tesseract continues when it is back.</template>
    </p>
  </div>
</template>
