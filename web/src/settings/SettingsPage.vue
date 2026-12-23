<script setup lang="ts">
import AppPage from "@/components/AppPage.vue"

import AccountSection from "./AccountSection.vue"
import SessionsSection from "./SessionsSection.vue"
import SignInsSection from "./SignInsSection.vue"
import WorkspacesSection from "./WorkspacesSection.vue"
</script>

<template>
  <AppPage title="Settings">
    <div class="space-y-10">
      <WorkspacesSection />
      <SignInsSection />
      <SessionsSection />
      <AccountSection />
    </div>
  </AppPage>
</template>
