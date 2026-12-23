<script setup lang="ts">
import { whenever } from "@vueuse/core"
import { useRouter } from "vue-router"

import { hasCode } from "@/api/errors"
import AppPage from "@/components/AppPage.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import { placeAddress } from "./address"
import { useFindPlace } from "./queries"

/** Opens a place in whichever workspace it is. */
const { placeId } = defineProps<{ placeId: string }>()

const router = useRouter()
const query = useFindPlace(placeId)
whenever(query.data, ({ workspace_id, id }) => router.replace(placeAddress(workspace_id, id)), {
  immediate: true,
})
</script>

<template>
  <AppPage title="Place">
    <p v-if="hasCode(query.error.value, 'not_found')">
      This place was removed, or it's in a workspace that isn't shared with you.
    </p>
    <QueryStatus v-else :query />
  </AppPage>
</template>
