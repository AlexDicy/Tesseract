<script setup lang="ts">
import type { UseMutationReturnType } from "@tanstack/vue-query"

import { describeError } from "@/api/errors"

const { mutation, describe = describeError } = defineProps<{
  mutation: Pick<
    // eslint-disable-next-line @typescript-eslint/no-explicit-any -- Any mutation has a status.
    UseMutationReturnType<any, Error, any, any>,
    "error" | "failureCount" | "isPaused" | "isPending"
  >
  /** For errors that mean something more specific here. */
  describe?: (error: unknown) => string
}>()
</script>

<template>
  <p v-if="mutation.error.value" role="alert" class="text-danger">
    {{ describe(mutation.error.value) }}
  </p>
  <p v-else-if="mutation.isPaused.value" role="status" class="text-muted">
    This needs a connection. It continues once there is one, if this page stays open.
  </p>
  <p
    v-else-if="mutation.isPending.value && mutation.failureCount.value > 0"
    role="status"
    class="text-muted"
  >
    The connection failed. Trying again…
  </p>
</template>
