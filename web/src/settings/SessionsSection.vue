<script setup lang="ts">
import type { Session } from "@/api/types"
import { describeBrowser } from "@/components/browser"
import ConfirmButton from "@/components/ConfirmButton.vue"
import { formatDay } from "@/components/dates"
import ListRow from "@/components/ListRow.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import { useEndSession, useSessions } from "./queries"

const query = useSessions()
const end = useEndSession()

const describe = ({ current, last_used_at }: Session) =>
  current ? "This browser" : `Last used ${formatDay(last_used_at)}`
</script>

<template>
  <PageSection title="Signed-in browsers">
    <ul v-if="query.data.value">
      <ListRow
        v-for="session in query.data.value"
        :key="session.id"
        :title="describeBrowser(session.user_agent)"
        :details="describe(session)"
      >
        <ConfirmButton
          v-if="!session.current"
          label="Sign out"
          :question="`Sign out ${describeBrowser(session.user_agent)}?`"
          :pending="end.isPending.value"
          @confirm="end.mutate(session.id)"
        />
      </ListRow>
    </ul>
    <QueryStatus v-else :query />
    <MutationStatus :mutation="end" />
  </PageSection>
</template>
