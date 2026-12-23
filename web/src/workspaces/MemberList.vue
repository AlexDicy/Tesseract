<script setup lang="ts">
import ConfirmButton from "@/components/ConfirmButton.vue"
import ListRow from "@/components/ListRow.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import { useMembers, useRemoveMember } from "./queries"
import { ROLES } from "./roles"

const { workspaceId } = defineProps<{ workspaceId: string; canRemove: boolean }>()

const query = useMembers(workspaceId)
const remove = useRemoveMember(workspaceId)
</script>

<template>
  <PageSection title="Members">
    <ul v-if="query.data.value">
      <ListRow
        v-for="{ user_id, user_name, role } in query.data.value"
        :key="user_id"
        :title="user_name"
        :details="ROLES[role].name"
      >
        <!-- Owners cannot be removed. -->
        <ConfirmButton
          v-if="canRemove && role !== 'owner'"
          label="Remove"
          :question="`Stop sharing this workspace with ${user_name}?`"
          :pending="remove.isPending.value"
          @confirm="remove.mutate(user_id)"
        />
      </ListRow>
    </ul>
    <QueryStatus v-else :query />
    <MutationStatus :mutation="remove" />
  </PageSection>
</template>
