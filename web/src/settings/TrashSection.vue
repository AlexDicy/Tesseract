<script setup lang="ts">
import { RouterLink } from "vue-router"

import ListRow from "@/components/ListRow.vue"
import PageSection from "@/components/PageSection.vue"
</script>

<template>
  <PageSection title="Trash">
    <ul>
      <ListRow title="Deleted notes and items" details="Can be restored for 30 days">
        <RouterLink to="/trash" class="rounded-lg px-4 py-2.5 text-accent hover:bg-raised">
          Open<span class="sr-only"> the trash</span>
        </RouterLink>
      </ListRow>
    </ul>
  </PageSection>
</template>
