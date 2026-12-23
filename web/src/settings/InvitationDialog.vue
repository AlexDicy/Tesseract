<script setup lang="ts">
import type { InvitationLink } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import AppDialog from "@/components/AppDialog.vue"
import CopyField from "@/components/CopyField.vue"
import { formatDay } from "@/components/dates"

/** Open while there is one. */
const invitation = defineModel<InvitationLink>()
</script>

<template>
  <AppDialog
    :open="invitation !== undefined"
    label="Invitation"
    @update:open="invitation = undefined"
  >
    <div v-if="invitation" class="space-y-4">
      <CopyField :label="`Send this link to ${invitation.user_name}`" :text="invitation.link" />
      <p class="text-sm text-muted">
        It works once, until {{ formatDay(invitation.expires_at) }}. Whoever opens it can sign in as
        {{ invitation.user_name }}, so send it privately. You can't see it again after this.
      </p>
      <div class="flex justify-end">
        <AppButton kind="quiet" @click="invitation = undefined">Done</AppButton>
      </div>
    </div>
  </AppDialog>
</template>
