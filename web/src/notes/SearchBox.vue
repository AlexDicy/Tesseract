<script setup lang="ts">
import { useTemplateRef } from "vue"

import AppIcon from "@/components/AppIcon.vue"

const model = defineModel<string>({ required: true })
const input = useTemplateRef("input")
</script>

<template>
  <!-- Results come while typing, so submitting only has to put the phone's keyboard away. -->
  <form role="search" class="relative" @submit.prevent="input?.blur()">
    <AppIcon name="search" class="pointer-events-none absolute top-4.5 left-4 text-muted" />
    <input
      ref="input"
      v-model="model"
      type="search"
      enterkeyhint="search"
      autocomplete="off"
      aria-label="Search your notes and items"
      placeholder="What are you looking for?"
      class="h-14 w-full rounded-xl bg-raised pr-4 pl-12 text-lg placeholder:text-muted"
    />
  </form>
</template>
