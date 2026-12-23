<script setup lang="ts">
import type { UseQueryReturnType } from "@tanstack/vue-query"

import { describeError } from "@/api/errors"

import AppButton from "./AppButton.vue"

/** For the time until the query has data. */
defineProps<{ query: Pick<UseQueryReturnType<unknown, Error>, "error" | "isPaused" | "refetch"> }>()
</script>

<template>
  <div v-if="query.error.value" role="alert" class="space-y-4">
    <p>{{ describeError(query.error.value) }}</p>
    <AppButton @click="query.refetch()">Try again</AppButton>
  </div>
  <p v-else-if="query.isPaused.value" class="text-muted">This needs a connection.</p>
  <p v-else class="appear-late text-muted">Loading…</p>
</template>
