<script setup lang="ts">
import AppPage from "@/components/AppPage.vue"
import InstallSection from "@/installation/InstallSection.vue"

import AccountSection from "./AccountSection.vue"
import AiAppsSection from "./AiAppsSection.vue"
import PeopleSection from "./PeopleSection.vue"
import { useMe, useServerVersion } from "./queries"
import SessionsSection from "./SessionsSection.vue"
import SignInsSection from "./SignInsSection.vue"
import TransferSection from "./TransferSection.vue"
import TrashSection from "./TrashSection.vue"
import WorkspacesSection from "./WorkspacesSection.vue"

const { data: me } = useMe()
const { data: server } = useServerVersion()
</script>

<template>
  <AppPage title="Settings">
    <div class="space-y-10">
      <WorkspacesSection />
      <PeopleSection v-if="me?.is_administrator" :me />
      <TrashSection />
      <TransferSection />
      <AiAppsSection />
      <InstallSection />
      <SignInsSection />
      <SessionsSection />
      <AccountSection />
      <p v-if="server" class="text-sm text-muted">Tesseract {{ server.version }}</p>
    </div>
  </AppPage>
</template>
