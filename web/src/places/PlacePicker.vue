<script setup lang="ts">
import { computed, ref, useTemplateRef } from "vue"

import AppButton from "@/components/AppButton.vue"
import AppIcon from "@/components/AppIcon.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import TextField from "@/components/TextField.vue"

import PlaceBrowser from "./PlaceBrowser.vue"
import PlaceOptions from "./PlaceOptions.vue"
import { usePlaces } from "./queries"
import { rememberPlace, useRecentPlaces } from "./recent"
import { describePath, findPlaces } from "./tree"

const { workspaceId } = defineProps<{ workspaceId: string }>()
/** The id of the place, or null if it is unknown. */
const model = defineModel<string | null>({ required: true })

const query = usePlaces(workspaceId)
const places = computed(() => query.data.value ?? [])
const dialog = useTemplateRef("dialog")
const isOpen = ref(false)
/** The place whose contents are shown. */
const openedId = ref<string | null>(null)
const opened = computed(() => places.value.find(({ id }) => id === openedId.value))
const typed = ref("")
const isSearching = computed(() => typed.value.trim() !== "")
const found = computed(() => findPlaces(places.value, typed.value))
const recentIds = useRecentPlaces(workspaceId)
/** Only until the person begins to look through the places. */
const recent = computed(() =>
  openedId.value === model.value
    ? recentIds.value
        .filter((id) => id !== model.value)
        .flatMap((id) => places.value.find((place) => place.id === id) ?? [])
    : [],
)

function open() {
  openedId.value = model.value
  typed.value = ""
  isOpen.value = true
  dialog.value?.showModal()
}

function choose(id: string | null) {
  model.value = id
  if (id) rememberPlace(workspaceId, id)
  dialog.value?.close()
}
</script>

<template>
  <button
    type="button"
    class="flex min-h-11 min-w-0 grow items-center gap-2 rounded-lg border border-line px-3 py-2 text-left hover:bg-raised"
    @click="open"
  >
    <AppIcon name="pin" class="text-muted" />
    <span v-if="model" class="wrap-anywhere">{{ describePath(places, model) }}</span>
    <span v-else class="text-muted">Choose a place</span>
  </button>

  <!-- Outside the form around the button, because it contains a form itself. -->
  <Teleport to="body">
    <dialog
      ref="dialog"
      aria-label="Choose a place"
      class="backdrop:bg-black/40 m-auto max-h-[85dvh] w-[min(28rem,calc(100vw-2rem))] rounded-xl border border-line bg-page p-5 text-ink"
      @close="isOpen = false"
    >
      <div v-if="isOpen" class="space-y-4">
        <QueryStatus v-if="!query.data.value" :query />
        <TextField v-if="places.length > 0" v-model="typed" label="Find a place" type="search" />
        <template v-if="isSearching">
          <PlaceOptions label="Places found" :options="found" :places @choose="choose" />
          <p v-if="found.length === 0" role="status" class="text-muted">No place has this name.</p>
        </template>
        <template v-else-if="query.data.value">
          <section v-if="recent.length > 0">
            <h2 class="text-sm text-muted">Chosen last</h2>
            <PlaceOptions label="Chosen last" :options="recent" :places @choose="choose" />
          </section>
          <PlaceBrowser v-model="openedId" :workspace-id="workspaceId" :places />
        </template>

        <div class="flex flex-wrap justify-end gap-2">
          <AppButton kind="quiet" @click="dialog?.close()">Cancel</AppButton>
          <AppButton v-if="model && !opened" @click="choose(null)">Unknown place</AppButton>
          <AppButton
            v-if="opened && !isSearching"
            kind="primary"
            class="min-w-0"
            @click="choose(opened.id)"
          >
            <span class="truncate">Choose {{ opened.name }}</span>
          </AppButton>
        </div>
      </div>
    </dialog>
  </Teleport>
</template>
