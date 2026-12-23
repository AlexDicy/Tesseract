<script setup lang="ts">
import { RouterLink } from "vue-router"

import ListRow from "@/components/ListRow.vue"
import PageSection from "@/components/PageSection.vue"
</script>

<template>
  <PageSection title="Export and import">
    <ul>
      <ListRow title="Your data as a file" details="To keep, or for another Tesseract">
        <RouterLink
          to="/export-and-import"
          class="rounded-lg px-4 py-2.5 text-accent hover:bg-raised"
        >
          Open<span class="sr-only"> export and import</span>
        </RouterLink>
      </ListRow>
    </ul>
  </PageSection>
</template>
