<script setup lang="ts">
import AppButton from "@/components/AppButton.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import { useUnsentNotes } from "@/offline/queries"
import { useSignOut } from "@/sign-in/session"

import { useMe } from "./queries"
import RenameForm from "./RenameForm.vue"

const { data: me } = useMe()
const signOut = useSignOut()
const { data: unsent } = useUnsentNotes()
</script>

<template>
  <PageSection title="Account">
    <RenameForm v-if="me" :current="me.name" />
    <ConfirmButton
      v-if="unsent?.length"
      label="Sign out"
      question="Some notes or items haven't been sent yet. Signing out deletes them."
      :pending="signOut.isPending.value"
      @confirm="signOut.mutate()"
    />
    <AppButton v-else :pending="signOut.isPending.value" @click="signOut.mutate()">
      Sign out
    </AppButton>
    <MutationStatus :mutation="signOut" />
  </PageSection>
</template>
