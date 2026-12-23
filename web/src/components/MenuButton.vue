<script setup lang="ts">
import { onClickOutside, onKeyStroke } from "@vueuse/core"
import { ref, useTemplateRef } from "vue"

import IconButton from "./IconButton.vue"

/** Its slot holds one `MenuItem` for each action. */
defineProps<{ label: string }>()

const isOpen = ref(false)
const menu = useTemplateRef("menu")
const close = () => (isOpen.value = false)

onClickOutside(menu, close)
onKeyStroke("Escape", () => {
  if (!isOpen.value) return
  close()
  menu.value?.querySelector("button")?.focus()
})
</script>

<template>
  <div ref="menu" class="relative">
    <IconButton :label icon="more" :aria-expanded="isOpen" @click="isOpen = !isOpen" />
    <ul
      v-if="isOpen"
      class="absolute top-full right-0 z-10 max-w-[calc(100vw-2rem)] min-w-48 rounded-xl border border-line bg-page py-1.5 shadow-lg"
      @click="close"
    >
      <slot />
    </ul>
  </div>
</template>
