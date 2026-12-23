<script setup lang="ts">
import AppButton from "@/components/AppButton.vue"
import PageSection from "@/components/PageSection.vue"

import { isAppleTouchBrowser, isInstalled, useInstallOffer } from "./prompt"

const { offer, install } = useInstallOffer()
const canAddByHand = isAppleTouchBrowser() && !isInstalled()
</script>

<template>
  <PageSection v-if="offer" title="App">
    <p class="text-sm text-muted">
      Open Tesseract from your home screen. On Android, you can then also share text and photos from
      other apps into it.
    </p>
    <AppButton @click="install">Install</AppButton>
  </PageSection>
  <PageSection v-else-if="canAddByHand" title="App">
    <p class="text-sm text-muted">
      To open Tesseract from your home screen, choose "Add to Home Screen" in the browser's share
      menu. iPhones and iPads don't let web apps receive what you share from other apps.
    </p>
  </PageSection>
</template>
