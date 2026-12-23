<script setup lang="ts">
import { useMutation, useQuery } from "@tanstack/vue-query"
import { RouterLink } from "vue-router"

import { api, dataOf } from "@/api/client"
import { hasCode } from "@/api/errors"
import AppButton from "@/components/AppButton.vue"
import { describeBrowser } from "@/components/browser"
import EntrancePage from "@/components/EntrancePage.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import { useInvitationToken } from "./invitation"
import { addPasskey } from "./passkeys"
import { useLinkProvider, useProviderName } from "./provider"
import ProviderFailure from "./ProviderFailure.vue"
import { useEnter } from "./session"

const token = useInvitationToken()
const enter = useEnter()
const provider = useProviderName()
const invitation = useQuery({
  queryKey: ["invitation", token],
  queryFn: () => dataOf(api.POST("/api/invitation", { body: { token } })),
})
const passkey = useMutation({
  mutationFn: () => addPasskey(describeBrowser(navigator.userAgent), token),
  onSuccess: enter,
  retry: false,
})
const account = useLinkProvider(token)
</script>

<template>
  <EntrancePage v-if="invitation.data.value" :title="`Welcome, ${invitation.data.value.user_name}`">
    <p>
      Create a passkey to get in. It uses your fingerprint, face or screen lock, so there is no
      password to remember.
    </p>
    <ProviderFailure v-if="passkey.isIdle.value" />
    <MutationStatus :mutation="passkey" />
    <MutationStatus :mutation="account" />
    <div class="grid gap-3">
      <AppButton kind="primary" :pending="passkey.isPending.value" @click="passkey.mutate()">
        Create a passkey
      </AppButton>
      <AppButton v-if="provider" :pending="account.isPending.value" @click="account.mutate()">
        Use {{ provider }} instead
      </AppButton>
    </div>
  </EntrancePage>

  <EntrancePage
    v-else-if="hasCode(invitation.error.value, 'not_found')"
    title="This invitation is no longer valid"
  >
    <p>
      It works once, and only for three days. If you already used it,
      <RouterLink to="/sign-in" class="text-accent underline">sign in</RouterLink>. Otherwise, ask
      for a new one.
    </p>
  </EntrancePage>

  <EntrancePage v-else title="Tesseract">
    <QueryStatus :query="invitation" />
  </EntrancePage>
</template>
