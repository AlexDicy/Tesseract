<script lang="ts">
import type { Stock } from "@/api/types"

/** The server refuses the same place twice, also if it is unknown. */
export const hasSamePlaceTwice = (stock: Stock[]) =>
  new Set(stock.map(({ place_id }) => place_id ?? null)).size < stock.length
</script>

<script setup lang="ts">
import { computed } from "vue"

import AppButton from "@/components/AppButton.vue"
import CountField from "@/components/CountField.vue"
import IconButton from "@/components/IconButton.vue"

import PlacePicker from "./PlacePicker.vue"

defineProps<{ workspaceId: string }>()
const model = defineModel<Stock[]>({ required: true })

const isAmbiguous = computed(() => hasSamePlaceTwice(model.value))

const change = (index: number, changed: Partial<Stock>) =>
  (model.value = model.value.map((stock, i) => (i === index ? { ...stock, ...changed } : stock)))
const remove = (index: number) => (model.value = model.value.filter((_, i) => i !== index))
const add = () => (model.value = [...model.value, { count: 1, place_id: null }])
</script>

<template>
  <fieldset class="space-y-2">
    <legend class="mb-1.5 text-sm font-medium">How many, and where</legend>
    <div v-for="(stock, index) in model" :key="index" class="flex flex-wrap items-center gap-2">
      <CountField
        :model-value="stock.count"
        label="How many"
        @update:model-value="change(index, { count: $event })"
      />
      <div class="flex min-w-60 grow items-center">
        <PlacePicker
          :model-value="stock.place_id ?? null"
          :workspace-id="workspaceId"
          @update:model-value="change(index, { place_id: $event })"
        />
        <IconButton
          v-if="model.length > 1"
          label="Remove this place"
          icon="close"
          @click="remove(index)"
        />
      </div>
    </div>
    <p v-if="isAmbiguous" role="alert" class="text-danger">
      The same place is here twice. Choose another, or remove one.
    </p>
    <AppButton v-else kind="quiet" class="-ml-4" @click="add">Also in another place</AppButton>
  </fieldset>
</template>
