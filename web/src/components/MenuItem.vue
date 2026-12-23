<script setup lang="ts">
defineProps<{ danger?: boolean }>()
const emit = defineEmits<{ choose: [] }>()
</script>

<template>
  <li>
    <button
      type="button"
      :class="{ 'text-danger': danger }"
      class="min-h-11 w-full px-4 text-left whitespace-nowrap hover:bg-raised"
      @click="emit('choose')"
    >
      <slot />
    </button>
  </li>
</template>
