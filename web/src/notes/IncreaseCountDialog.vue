<script setup lang="ts">
import { computed, ref } from "vue"

import type { Note, Stock } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import AppDialog from "@/components/AppDialog.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { addStock } from "@/places/add-stock"
import { usePlaces } from "@/places/queries"
import StockField, { hasSamePlaceTwice } from "@/places/StockField.vue"

import { useDraft } from "./drafts"
import { type Fields, fieldsOf } from "./fields"
import { useNote, useUpdateNote } from "./queries"

/** The new item was meant for `workspaceId`, and the one that is already there may be in another. */
const { item, newItem, workspaceId } = defineProps<{
  item: Note
  newItem: Fields
  workspaceId: string
}>()
const emit = defineEmits<{ close: []; added: [] }>()

const query = useNote(item.workspace_id, item.id)
const { data: places } = usePlaces(item.workspace_id)
const { data: newPlaces } = usePlaces(workspaceId)
const update = useUpdateNote(() => query.data.value ?? item, useDraft(item.workspace_id, item.id))

const changed = ref<Stock[]>()
const stock = computed({
  get: () =>
    changed.value ??
    (query.data.value && places.value && newPlaces.value
      ? addStock(
          { stock: query.data.value.stock, places: places.value },
          { stock: newItem.stock, places: newPlaces.value },
        )
      : undefined),
  set: (stock) => (changed.value = stock),
})

function save() {
  if (!query.data.value || !stock.value) return
  update.mutate(
    { ...fieldsOf(query.data.value), stock: stock.value },
    { onSuccess: () => emit("added") },
  )
}
</script>

<template>
  <AppDialog :open="true" :label="`Increase count of ${item.text}`" @update:open="emit('close')">
    <h2 class="mb-4 line-clamp-2 font-semibold wrap-anywhere">Increase count of {{ item.text }}</h2>
    <template v-if="stock">
      <StockField v-model="stock" :workspace-id="item.workspace_id" />
      <p class="mt-3 text-sm text-muted">
        The new ones are already counted.
        <template v-if="newItem.context || newItem.photoIds.length > 0">
          The other details and photos of the new item aren't kept.
        </template>
      </p>
      <MutationStatus :mutation="update" class="mt-3" />
    </template>
    <QueryStatus v-else :query />
    <div class="mt-5 flex justify-end gap-2">
      <AppButton kind="quiet" @click="emit('close')">Cancel</AppButton>
      <AppButton
        kind="primary"
        :pending="update.isPending.value"
        :disabled="!stock || hasSamePlaceTwice(stock) || update.isPending.value"
        @click="save"
      >
        {{ update.isPending.value ? "Saving…" : "Save" }}
      </AppButton>
    </div>
  </AppDialog>
</template>
