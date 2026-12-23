<script setup lang="ts">
import { ref } from "vue"

import type { SignIn } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import { describeBrowser } from "@/components/browser"
import ConfirmButton from "@/components/ConfirmButton.vue"
import { formatDay } from "@/components/dates"
import ListRow from "@/components/ListRow.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import TextField from "@/components/TextField.vue"
import { useLinkProvider, useProviderName } from "@/sign-in/provider"
import ProviderFailure from "@/sign-in/ProviderFailure.vue"

import { useAddPasskey, useRemoveSignIn, useSignIns } from "./queries"

const query = useSignIns()
const provider = useProviderName()
const passkeyName = ref(describeBrowser(navigator.userAgent))
const add = useAddPasskey()
const link = useLinkProvider()
const remove = useRemoveSignIn()

function describe({ kind, created_at, last_used_at }: SignIn) {
  const kindName = kind === "passkey" ? "Passkey" : (provider.value ?? "Linked account")
  const use = last_used_at ? `last used ${formatDay(last_used_at)}` : "not used yet"
  return `${kindName}, added ${formatDay(created_at)}, ${use}`
}
</script>

<template>
  <PageSection title="Ways to sign in">
    <ProviderFailure />
    <template v-if="query.data.value">
      <p v-if="query.data.value.length === 1" class="rounded-lg bg-raised p-3">
        You have only one. Add another, such as a passkey on a second device, so that you can still
        get in if you lose this one.
      </p>
      <ul>
        <ListRow
          v-for="signIn in query.data.value"
          :key="signIn.id"
          :title="signIn.name"
          :details="describe(signIn)"
        >
          <ConfirmButton
            v-if="query.data.value.length > 1"
            label="Remove"
            :question="`Remove ${signIn.name}? This also signs out the browsers that used it.`"
            :pending="remove.isPending.value"
            @confirm="remove.mutate(signIn.id)"
          />
        </ListRow>
      </ul>
      <MutationStatus :mutation="remove" />

      <form class="flex items-end gap-2" @submit.prevent="add.mutate(passkeyName)">
        <TextField v-model="passkeyName" label="Name for a new passkey" required maxlength="64" />
        <AppButton type="submit" :pending="add.isPending.value">Add</AppButton>
      </form>
      <MutationStatus :mutation="add" />
      <AppButton v-if="provider" :pending="link.isPending.value" @click="link.mutate()">
        Link {{ provider }}
      </AppButton>
      <MutationStatus :mutation="link" />
    </template>
    <QueryStatus v-else :query />
  </PageSection>
</template>
