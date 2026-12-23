<script setup lang="ts">
import { RouterView } from "vue-router"

import { useConnectionChecks } from "./offline/connection"
import OfflineNotice from "./offline/OfflineNotice.vue"
import { useSync } from "./offline/sync"

useConnectionChecks()
useSync()
</script>

<template>
  <OfflineNotice />
  <RouterView />
</template>
