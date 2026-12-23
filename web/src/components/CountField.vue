<script setup lang="ts">
import IconButton from "./IconButton.vue"

const MAX = 1_000_000

defineProps<{ label: string }>()
const model = defineModel<number>({ required: true })

/** Accepts what is typed, also while the field is empty for a moment. */
const set = (count: number) => (model.value = Math.min(Math.max(Math.trunc(count) || 0, 0), MAX))
</script>

<template>
  <div class="flex items-center rounded-lg border border-line">
    <IconButton label="One less" icon="minus" :disabled="model === 0" @click="set(model - 1)" />
    <input
      :value="model"
      type="number"
      inputmode="numeric"
      min="0"
      :max="MAX"
      :aria-label="label"
      class="h-11 w-14 [appearance:textfield] bg-transparent text-center tabular-nums [&::-webkit-inner-spin-button]:appearance-none"
      @input="set(($event.target as HTMLInputElement).valueAsNumber)"
      @focus="($event.target as HTMLInputElement).select()"
    />
    <IconButton label="One more" icon="plus" @click="set(model + 1)" />
  </div>
</template>
