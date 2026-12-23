<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, ref } from "vue"

import { describeError, hasCode } from "@/api/errors"
import type { InvitationLink, Me, Person } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import { formatDay } from "@/components/dates"
import ListRow from "@/components/ListRow.vue"
import MenuButton from "@/components/MenuButton.vue"
import MenuItem from "@/components/MenuItem.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import TextField from "@/components/TextField.vue"

import InvitationDialog from "./InvitationDialog.vue"
import { useAddPerson, useInvitePerson, usePeople, useWithdrawInvitation } from "./queries"

const { me } = defineProps<{ me: Me }>()

const query = usePeople()
const add = useAddPerson()
const invite = useInvitePerson()
const withdraw = useWithdrawInvitation()

const name = ref("")
/** Stays the same if the person tries again, so that only one is added. */
const newPerson = computed(() => ({ id: uuidv7(), name: name.value }))
const invitation = ref<InvitationLink>()

function describe({ id, is_administrator, can_sign_in, invited_until }: Person) {
  const link = invited_until
    ? `link valid until ${formatDay(invited_until)}`
    : !can_sign_in && "link expired"
  const parts = [
    id === me.id && "you",
    is_administrator && "administrator",
    !can_sign_in && "not joined yet",
    link,
  ]
  const text = parts.filter(Boolean).join(", ")
  return text.charAt(0).toUpperCase() + text.slice(1)
}

const describeAddError = (error: unknown) =>
  hasCode(error, "already_exists") ? "Someone here already has this name." : describeError(error)
const describeWithdrawError = (error: unknown) =>
  hasCode(error, "invalid")
    ? "They have signed in or saved something, so their account stays."
    : describeError(error)

function addPerson() {
  add.mutate(newPerson.value, {
    onSuccess(link) {
      name.value = ""
      invitation.value = link
    },
  })
}
</script>

<template>
  <PageSection title="People">
    <ul v-if="query.data.value">
      <ListRow
        v-for="person in query.data.value"
        :key="person.id"
        :title="person.name"
        :details="describe(person)"
      >
        <MenuButton v-if="person.id !== me.id" :label="`Actions for ${person.name}`">
          <MenuItem
            @choose="invite.mutate(person.id, { onSuccess: (link) => (invitation = link) })"
          >
            New sign-in link
          </MenuItem>
          <MenuItem v-if="!person.can_sign_in" danger @choose="withdraw.mutate(person.id)">
            Withdraw invitation
          </MenuItem>
        </MenuButton>
      </ListRow>
    </ul>
    <QueryStatus v-else :query />
    <MutationStatus :mutation="invite" />
    <MutationStatus :mutation="withdraw" :describe="describeWithdrawError" />
    <form class="flex items-end gap-2" @submit.prevent="addPerson">
      <TextField
        v-model="name"
        label="Name of someone new"
        required
        maxlength="64"
        autocomplete="off"
      />
      <AppButton type="submit" :pending="add.isPending.value">Invite</AppButton>
    </form>
    <MutationStatus :mutation="add" :describe="describeAddError" />
    <p class="text-sm text-muted">
      They get a workspace of their own. You can share others with them by their name.
    </p>
    <InvitationDialog v-model="invitation" />
  </PageSection>
</template>
