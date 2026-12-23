<script setup lang="ts">
import { encode } from "uqr"
import { computed } from "vue"

const { text } = defineProps<{ text: string }>()

/** Includes the empty border of 4 modules that readers need. */
const code = computed(() => encode(text, { ecc: "M", border: 4 }))
const path = computed(() =>
  code.value.data
    .flatMap((row, y) => row.map((isDark, x) => (isDark ? `M${x} ${y}h1v1h-1z` : "")))
    .join(""),
)
</script>

<template>
  <svg
    role="img"
    :aria-label="text"
    :viewBox="`0 0 ${code.size} ${code.size}`"
    shape-rendering="crispEdges"
  >
    <path :d="path" />
  </svg>
</template>
