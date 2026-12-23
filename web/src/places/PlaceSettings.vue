<script setup lang="ts">
import { computed, ref, useId } from "vue"

import { describeError, hasCode } from "@/api/errors"
import type { Place } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import ConfirmButton from "@/components/ConfirmButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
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
const emit = defineEmits<{ saved: []; removed: [] }>()

const change = useChangePlace(workspaceId, place.id)
const setLocation = useSetPlaceLocation(workspaceId, place.id)
const forgetLocation = useForgetPlaceLocation(workspaceId, place.id)
const remove = useRemovePlace(workspaceId, place.id)

const name = ref(place.name)
const parentId = ref(place.parent_id ?? null)
const parentFieldId = useId()
/** A place can't be inside itself. */
const possibleParents = computed(() =>
  places.filter(({ id }) => !pathOf(places, id).some((outer) => outer.id === place.id)),
)

const save = () =>
  change.mutate({ name: name.value, parent_id: parentId.value }, { onSuccess: () => emit("saved") })

const describe = (error: unknown) =>
  hasCode(error, "already_exists")
    ? "There is already a place with this name there."
    : describeError(error)
</script>

<template>
  <div class="space-y-3">
    <form class="space-y-3" @submit.prevent="save">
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
          @confirm="remove.mutate(undefined, { onSuccess: () => emit('removed') })"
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
        <ConfirmButton
          kind="plain"
          :label="place.has_location ? 'Update: I\'m there now' : 'I\'m there now'"
          :question="
            place.has_location
              ? `Replace the saved location of ${place.name} with where you are now?`
              : `Save where you are now as the location of ${place.name}?`
          "
          :answer="place.has_location ? 'Replace location' : 'Save location'"
          :pending="setLocation.isPending.value"
          @confirm="setLocation.mutate(undefined)"
        />
        <ConfirmButton
          v-if="place.has_location"
          kind="quiet"
          label="Forget the location"
          :question="`Forget the location of ${place.name}? Tesseract then no longer suggests it when you're there.`"
          answer="Forget location"
          :pending="forgetLocation.isPending.value"
          @confirm="forgetLocation.mutate(undefined)"
        />
      </div>
      <MutationStatus :mutation="setLocation" />
      <MutationStatus :mutation="forgetLocation" />
    </div>
  </div>
</template>
