<script setup lang="ts">
import { useLocalStorage } from "@vueuse/core"
import { computed, ref, useId } from "vue"

import AppButton from "@/components/AppButton.vue"
import AppPage from "@/components/AppPage.vue"
import CheckboxField from "@/components/CheckboxField.vue"
import CountField from "@/components/CountField.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { labelAddress } from "@/places/address"
import { usePlaces } from "@/places/queries"
import { describePath, withDepths } from "@/places/tree"

import LabelSheets from "./LabelSheets.vue"
import { type PaperId, PAPERS } from "./papers"

const { workspaceId, placeId = undefined } = defineProps<{
  workspaceId: string
  /** Offers only this place, and what is inside it. */
  placeId?: string
}>()

const query = usePlaces(workspaceId)
const places = computed(() => query.data.value ?? [])
const choices = computed(() => withDepths(places.value, placeId))

const chosen = ref(new Set(placeId ? [placeId] : []))
const isChosen = (id: string) => chosen.value.has(id)
const choose = (id: string, isWanted: boolean) =>
  isWanted ? chosen.value.add(id) : chosen.value.delete(id)
const areAllChosen = computed({
  get: () => choices.value.every(({ place }) => isChosen(place.id)),
  set: (all) => (chosen.value = new Set(all ? choices.value.map(({ place }) => place.id) : [])),
})

const paperId = useLocalStorage<PaperId>("label-paper", "plain")
const paper = computed(() => PAPERS[paperId.value] ?? PAPERS.plain)
const paperFieldId = useId()
const alreadyUsed = ref(0)
const used = computed(() =>
  paper.value.page === "plain"
    ? 0
    : Math.min(alreadyUsed.value, paper.value.columns * paper.value.rows - 1),
)
const showsPath = ref(false)

const labels = computed(() =>
  choices.value
    .filter(({ place }) => isChosen(place.id))
    .map(({ place }) => ({
      address: labelAddress(place.id),
      name: place.name,
      path: showsPath.value ? describePath(places.value, place.parent_id) : undefined,
    })),
)

const print = () => window.print()
</script>

<template>
  <AppPage title="Print labels">
    <QueryStatus v-if="!query.data.value" :query />
    <p v-else-if="choices.length === 0" class="text-muted">There are no places here.</p>
    <form v-else class="space-y-6" @submit.prevent="print">
      <p class="text-muted">
        Scan a label with your phone's camera to see what is inside, or to add something. It keeps
        working when you rename or move the place.
      </p>

      <fieldset>
        <legend class="font-semibold">Places</legend>
        <CheckboxField v-if="choices.length > 1" v-model="areAllChosen" label="All" />
        <CheckboxField
          v-for="{ place, depth } in choices"
          :key="place.id"
          :model-value="isChosen(place.id)"
          :label="place.name"
          :style="{ paddingLeft: `${Math.min(depth, 6) * 1.5}rem` }"
          @update:model-value="choose(place.id, $event)"
        />
      </fieldset>

      <div class="space-y-3">
        <div>
          <label :for="paperFieldId" class="mb-1.5 block font-semibold">Paper</label>
          <select
            :id="paperFieldId"
            v-model="paperId"
            class="h-11 w-full rounded-lg border border-line bg-page px-3"
          >
            <option v-for="({ name }, id) in PAPERS" :key="id" :value="id">{{ name }}</option>
          </select>
        </div>
        <div v-if="paper.page !== 'plain'">
          <p class="mb-1.5 text-sm text-muted">Labels already used on the first sheet</p>
          <CountField
            v-model="alreadyUsed"
            label="Labels already used on the first sheet"
            class="w-fit"
          />
        </div>
        <CheckboxField v-model="showsPath" label="Also print where the place is" />
      </div>

      <div class="space-y-2">
        <AppButton type="submit" kind="primary" :disabled="labels.length === 0">
          Print {{ labels.length === 1 ? "1 label" : `${labels.length} labels` }}
        </AppButton>
        <p v-if="paper.page !== 'plain'" class="text-sm text-muted">
          Print at 100%, not fitted to the page. Try it on plain paper first.
        </p>
      </div>
    </form>
    <LabelSheets :labels :paper :used />
  </AppPage>
</template>
