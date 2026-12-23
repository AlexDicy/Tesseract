<script setup lang="ts">
import { computed } from "vue"
import { RouterLink } from "vue-router"

import AppIcon from "@/components/AppIcon.vue"
import { addressOf } from "@/notes/address"

import { describeProblem } from "./problems"
import { useUnsentNotes } from "./queries"
import { noteOf } from "./unsent"

const { data: notes } = useUnsentNotes()
const refused = computed(() =>
  notes.value?.flatMap((unsent) =>
    unsent.problem ? { note: noteOf(unsent), reason: describeProblem(unsent.problem) } : [],
  ),
)
</script>

<template>
  <section v-if="refused?.length" aria-label="Couldn't be sent" class="mt-6">
    <h2 class="text-sm text-muted">Couldn't be sent</h2>
    <ul class="-mx-4 divide-y divide-line">
      <li v-for="{ note, reason } in refused" :key="note.id">
        <RouterLink
          :to="addressOf(note)"
          class="flex min-h-14 items-center gap-3 px-4 py-2 hover:bg-raised"
        >
          <span class="min-w-0 grow">
            <span class="block truncate">{{ note.text }}</span>
            <span class="block text-sm text-danger">{{ reason }}</span>
          </span>
          <AppIcon name="next" />
        </RouterLink>
      </li>
    </ul>
  </section>
</template>
