<script setup lang="ts">
import { useId } from "vue"

defineOptions({ inheritAttrs: false })
defineProps<{ label: string }>()
const model = defineModel<string>({ required: true })

const id = useId()
</script>

<template>
  <div class="min-w-0 grow">
    <label :for="id" class="mb-1 block text-sm text-muted">{{ label }}</label>
    <input
      :id
      v-model="model"
      v-bind="$attrs"
      class="h-11 w-full rounded-lg border border-line bg-transparent px-3 placeholder:text-muted"
    />
  </div>
</template>
