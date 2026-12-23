<script setup lang="ts">
import { computed } from "vue"
import { RouterLink } from "vue-router"

import type { Note } from "@/api/types"
import { afterTyping } from "@/components/after-typing"
import AppButton from "@/components/AppButton.vue"
import { photoAddress } from "@/photos/upload"
import StockLines from "@/places/StockLines.vue"
import { canEdit } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import { addressOf } from "./address"
import { useSimilarItems } from "./queries"

/** The closest ones may still be something else, so this leaves the decision to the person. */
const { name } = defineProps<{ name: string; disabled: boolean }>()
const emit = defineEmits<{ choose: [item: Note] }>()

const typedName = afterTyping(() => name)
const { data: items, isPlaceholderData } = useSimilarItems(typedName)
const { data: workspaces } = useWorkspaces()
const similar = computed(() =>
  items.value?.map((item) => ({
    item,
    workspace: workspaces.value?.find(({ id }) => id === item.workspace_id),
  })),
)
</script>

<template>
  <section v-if="typedName && similar?.length" aria-label="Closest things you own">
    <h2 class="text-sm font-medium">Closest things you own</h2>
    <ul
      class="mt-1.5 divide-y divide-line rounded-lg border border-line"
      :class="{ 'opacity-50': isPlaceholderData }"
    >
      <li
        v-for="{ item, workspace } in similar"
        :key="item.id"
        class="flex flex-col items-start gap-3 p-3 sm:flex-row sm:items-center"
      >
        <RouterLink :to="addressOf(item)" class="flex min-w-0 grow items-center gap-3">
          <img
            v-if="item.photo_ids[0]"
            :src="photoAddress(item.workspace_id, item.photo_ids[0], 'small')"
            alt=""
            class="size-12 shrink-0 rounded-lg bg-raised object-cover"
          />
          <div class="min-w-0 text-sm">
            <p class="line-clamp-2 text-base wrap-anywhere">{{ item.text }}</p>
            <StockLines :stock="item.stock" :workspace-id="item.workspace_id" />
            <p v-if="workspaces && workspaces.length > 1" class="text-muted">
              {{ workspace?.name }}
            </p>
          </div>
        </RouterLink>
        <AppButton v-if="workspace && canEdit(workspace)" :disabled @click="emit('choose', item)">
          Increase count
        </AppButton>
      </li>
    </ul>
  </section>
</template>
