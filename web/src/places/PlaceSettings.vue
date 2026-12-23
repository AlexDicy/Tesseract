<script setup lang="ts">
import { computed, ref, useId } from "vue"

import { describeError, hasCode } from "@/api/errors"
import type { Place } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import { useGoBack } from "@/components/go-back"
import MutationStatus from "@/components/MutationStatus.vue"
import PageSection from "@/components/PageSection.vue"
import TextField from "@/components/TextField.vue"

import {
  useChangePlace,
  useForgetPlaceLocation,
  useRemovePlace,
  useSetPlaceLocation,
} from "./queries"
import { describePath, pathOf } from "./tree"

const { workspaceId, place, places } = defineProps<{
  workspaceId: string
  place: Place
  places: Place[]
}>()

const change = useChangePlace(workspaceId, place.id)
const setLocation = useSetPlaceLocation(workspaceId, place.id)
const forgetLocation = useForgetPlaceLocation(workspaceId, place.id)
const remove = useRemovePlace(workspaceId, place.id)
const goBack = useGoBack()

const name = ref(place.name)
const parentId = ref(place.parent_id ?? null)
const parentFieldId = useId()
/** A place can't be inside itself. */
const possibleParents = computed(() =>
  places.filter(({ id }) => !pathOf(places, id).some((outer) => outer.id === place.id)),
)

const describe = (error: unknown) =>
  hasCode(error, "already_exists")
    ? "There is already a place with this name there."
    : describeError(error)
</script>

<template>
  <PageSection title="About this place">
    <form class="space-y-3" @submit.prevent="change.mutate({ name, parent_id: parentId })">
      <TextField v-model="name" label="Name" required maxlength="64" autocomplete="off" />
      <div v-if="possibleParents.length > 0">
        <label :for="parentFieldId" class="mb-1 block text-sm text-muted">Inside</label>
        <select
          :id="parentFieldId"
          v-model="parentId"
          class="h-11 w-full rounded-lg border border-line bg-page px-3"
        >
          <option :value="null">Nothing else</option>
          <option v-for="{ id } in possibleParents" :key="id" :value="id">
            {{ describePath(places, id) }}
          </option>
        </select>
      </div>
      <MutationStatus :mutation="change" :describe />
      <MutationStatus :mutation="remove" />
      <div class="flex gap-2">
        <AppButton type="submit" :pending="change.isPending.value">Save</AppButton>
        <ConfirmButton
          class="ml-auto"
          label="Remove"
          :question="`Remove ${place.name}?`"
          :pending="remove.isPending.value"
          @confirm="remove.mutate(undefined, { onSuccess: goBack })"
        />
      </div>
    </form>

    <div v-if="!place.parent_id" class="space-y-3 pt-3">
      <p class="text-sm text-muted">
        {{
          place.has_location
            ? "Tesseract knows roughly where this is, and suggests it for new items when you're there."
            : "Tesseract can suggest this place for new items when you're there."
        }}
      </p>
      <div class="flex flex-wrap gap-2">
        <AppButton :pending="setLocation.isPending.value" @click="setLocation.mutate(undefined)">
          {{ place.has_location ? "Update: I'm there now" : "I'm there now" }}
        </AppButton>
        <AppButton
          v-if="place.has_location"
          kind="quiet"
          :pending="forgetLocation.isPending.value"
          @click="forgetLocation.mutate(undefined)"
        >
          Forget the location
        </AppButton>
      </div>
      <MutationStatus :mutation="setLocation" />
      <MutationStatus :mutation="forgetLocation" />
    </div>
  </PageSection>
</template>
