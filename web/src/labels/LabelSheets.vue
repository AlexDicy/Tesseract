<script setup lang="ts">
import { computed } from "vue"

import { type Paper, sheetsOf } from "./papers"
import PlaceLabel from "./PlaceLabel.vue"

export interface Label {
  address: string
  name: string
  path?: string
}

const { labels, paper, used } = defineProps<{
  labels: Label[]
  paper: Paper
  /** How many labels of the first sheet are gone already. */
  used: number
}>()

const sheets = computed(() => sheetsOf(labels, paper, used))
</script>

<template>
  <!-- Only on paper, and then instead of the page. See style.css. -->
  <Teleport to="body">
    <div class="label-sheets">
      <div
        v-for="(sheet, index) in sheets"
        :key="index"
        :class="`label-sheet-${paper.page}`"
        :style="{
          gridTemplateColumns: `repeat(${paper.columns}, ${paper.width}mm)`,
          gridTemplateRows: `repeat(${paper.rows}, ${paper.height}mm)`,
          columnGap: `${paper.gap}mm`,
        }"
      >
        <template v-for="(label, position) in sheet" :key="position">
          <PlaceLabel
            v-if="label"
            v-bind="label"
            :paper
            :class="{ 'outline-[0.2mm] outline-[#999] outline-dashed': paper.page === 'plain' }"
          />
          <span v-else />
        </template>
      </div>
    </div>
  </Teleport>
</template>
