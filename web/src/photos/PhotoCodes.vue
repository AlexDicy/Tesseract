<script setup lang="ts">
import type { Note } from "@/api/types"
import ConfirmButton from "@/components/ConfirmButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"

import { useCodes, useRemoveCode } from "./queries"

const { note } = defineProps<{ note: Note; canRemove?: boolean }>()

const { data: codes } = useCodes(note)
const remove = useRemoveCode(note)

const isWebAddress = (text: string) => /^https?:\/\/\S+$/i.test(text)
</script>

<template>
  <PageSection v-if="codes?.length" title="Read from the photos">
    <ul class="divide-y divide-line">
      <li v-for="{ id, format, text } in codes" :key="id" class="flex items-center gap-3 py-2">
        <div class="min-w-0 grow">
          <p class="wrap-anywhere">
            <a
              v-if="isWebAddress(text)"
              :href="text"
              target="_blank"
              rel="noopener noreferrer"
              class="underline"
              >{{ text }}</a
            >
            <template v-else>{{ text }}</template>
          </p>
          <p class="text-sm text-muted">{{ format }}</p>
        </div>
        <ConfirmButton
          v-if="canRemove"
          label="Remove"
          question="Remove this? You can then no longer find the item by it."
          :pending="remove.isPending.value && remove.variables.value === id"
          @confirm="remove.mutate(id)"
        />
      </li>
    </ul>
    <MutationStatus :mutation="remove" />
  </PageSection>
</template>
