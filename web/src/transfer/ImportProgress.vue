<script setup lang="ts">
import type { Import } from "@/api/types"
import ProgressBar from "@/components/ProgressBar.vue"

import { countPhotos, countRecords } from "./describe"

const { data } = defineProps<{ data: Import }>()
</script>

<template>
  <template v-if="data.status === 'importing'">
    <p role="status">
      Importing… {{ (data.progress.added + data.progress.known).toLocaleString() }} of
      {{ countRecords(data.progress.total) }}
    </p>
    <ProgressBar
      label="Importing"
      :value="(data.progress.added + data.progress.known) / Math.max(data.progress.total, 1)"
    />
    <p class="text-sm text-muted">This goes on when you close the page.</p>
  </template>
  <template v-else>
    <p v-if="data.status === 'done'" role="status">
      Imported {{ countRecords(data.progress.added) }}.
    </p>
    <p v-else role="alert">
      <span class="text-danger">The import has stopped before its end.</span>
      {{ countRecords(data.progress.added) }} of {{ data.progress.total.toLocaleString() }} were
      imported and stay. Try again to import the rest.
    </p>
    <p v-if="data.progress.known > 0">
      You already had {{ countRecords(data.progress.known) }}, maybe in the trash.
    </p>
  </template>
  <p v-if="data.progress.refused_photos > 0" role="alert">
    {{ countPhotos(data.progress.refused_photos) }} couldn't be read and were left out.
  </p>
</template>
