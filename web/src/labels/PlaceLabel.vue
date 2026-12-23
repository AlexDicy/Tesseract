<script setup lang="ts">
import { computed } from "vue"

import QrCode from "@/components/QrCode.vue"

import type { Paper } from "./papers"

const {
  paper,
  name,
  path = undefined,
} = defineProps<{
  paper: Paper
  address: string
  name: string
  /** Where the place is. */
  path?: string
}>()

const MARGIN = 2
/** Two lines. */
const PATH_HEIGHT = 7
/** Of a wide bold letter, compared to its height. */
const LETTER_WIDTH = 0.7
const LINE_HEIGHT = 1.2

const codeSize = computed(() => Math.min(paper.height, paper.width / 2, 40))
/** As large as fits, without breaking a word unless it is very long. */
const text = computed(() => {
  const width = paper.width - codeSize.value - MARGIN
  const height = paper.height - 2 * MARGIN - (path ? PATH_HEIGHT : 0)
  const longestWord = Math.max(...name.split(/\s+/).map((word) => word.length))
  const toFitWord = width / (longestWord * LETTER_WIDTH)
  const toFitAll = Math.sqrt((width * height) / (name.length * LETTER_WIDTH * LINE_HEIGHT))
  const size = Math.min(Math.max(Math.min(toFitWord, toFitAll), 2.5), 7)
  return { size, lines: Math.floor(height / (size * LINE_HEIGHT)) }
})
</script>

<template>
  <div
    class="flex items-center overflow-hidden"
    :style="{ width: `${paper.width}mm`, height: `${paper.height}mm` }"
  >
    <QrCode
      :text="address"
      class="shrink-0"
      :style="{ width: `${codeSize}mm`, height: `${codeSize}mm` }"
    />
    <div class="min-w-0 grow wrap-anywhere" :style="{ paddingRight: `${MARGIN}mm` }">
      <p
        class="line-clamp-(--lines) font-bold"
        :style="{ fontSize: `${text.size}mm`, lineHeight: LINE_HEIGHT, '--lines': text.lines }"
      >
        {{ name }}
      </p>
      <p v-if="path" class="mt-[0.5mm] line-clamp-2 text-[2.5mm] leading-tight">{{ path }}</p>
    </div>
  </div>
</template>
