<script setup lang="ts">
import AppPage from "@/components/AppPage.vue"

import ExportSection from "./ExportSection.vue"
import ImportSection from "./ImportSection.vue"
</script>

<template>
  <AppPage title="Export and import">
    <div class="space-y-10">
      <ExportSection />
      <ImportSection />
    </div>
  </AppPage>
</template>
