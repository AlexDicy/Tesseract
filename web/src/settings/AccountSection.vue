<script setup lang="ts">
import AppButton from "@/components/AppButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import { useSignOut } from "@/sign-in/session"

import { useMe } from "./queries"

const { data: me } = useMe()
const signOut = useSignOut()
</script>

<template>
  <PageSection title="Account">
    <p v-if="me">
      Signed in as <strong class="font-medium">{{ me.name }}</strong>
    </p>
    <AppButton :pending="signOut.isPending.value" @click="signOut.mutate()">Sign out</AppButton>
    <MutationStatus :mutation="signOut" />
  </PageSection>
</template>
