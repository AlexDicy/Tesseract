<script setup lang="ts">
import { computed } from "vue"

const { text } = defineProps<{ text: string }>()

/** Leaves out punctuation after an address. */
const ADDRESS = /(https?:\/\/\S*[^\s.,;:!?'")\]}>])/i

/** Every second part is an address. */
const parts = computed(() => text.split(ADDRESS))
</script>

<template>
  <p class="wrap-anywhere whitespace-pre-line">
    <template v-for="(part, index) in parts" :key="index">
      <a
        v-if="index % 2 === 1"
        :href="part"
        target="_blank"
        rel="noopener noreferrer"
        class="text-accent underline"
        >{{ part }}</a
      >
      <template v-else>{{ part }}</template>
    </template>
  </p>
</template>
