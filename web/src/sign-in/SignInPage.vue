<script setup lang="ts">
import { useMutation } from "@tanstack/vue-query"

import AppButton from "@/components/AppButton.vue"
import EntrancePage from "@/components/EntrancePage.vue"
import MutationStatus from "@/components/MutationStatus.vue"

import { signInWithPasskey } from "./passkeys"
import { useProviderName, useProviderSignIn } from "./provider"
import ProviderFailure from "./ProviderFailure.vue"
import { useEnter } from "./session"

const enter = useEnter()
const provider = useProviderName()
const passkey = useMutation({ mutationFn: signInWithPasskey, onSuccess: enter, retry: false })
const account = useProviderSignIn()
</script>

<template>
  <EntrancePage title="Tesseract">
    <ProviderFailure v-if="passkey.isIdle.value" />
    <MutationStatus :mutation="passkey" />
    <MutationStatus :mutation="account" />
    <div class="grid gap-3">
      <AppButton kind="primary" :pending="passkey.isPending.value" @click="passkey.mutate()">
        Sign in with a passkey
      </AppButton>
      <AppButton v-if="provider" :pending="account.isPending.value" @click="account.mutate()">
        Continue with {{ provider }}
      </AppButton>
    </div>
    <p class="text-sm text-muted">
      New here, or lost your passkey? Ask whoever runs this Tesseract for an invitation link.
    </p>
  </EntrancePage>
</template>
