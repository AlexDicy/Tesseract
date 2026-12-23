<script setup lang="ts">
import NoteSummary from "@/notes/NoteSummary.vue"

import { describeProblem } from "./problems"
import type { UnsentNote } from "./unsent"

defineProps<{ unsent: UnsentNote }>()
</script>

<template>
  <div role="status" class="space-y-3">
    <p v-if="!unsent.problem" class="text-muted">
      Not sent yet. This device sends it once there is a connection.
    </p>
    <p v-else class="text-danger">This couldn't be sent. {{ describeProblem(unsent.problem) }}</p>
    <template v-if="unsent.problem === 'changed' && unsent.original">
      <p>Saving replaces what it says there now, which stays in its earlier versions:</p>
      <NoteSummary :note="unsent.original" class="rounded-lg bg-raised p-3" />
    </template>
  </div>
</template>
