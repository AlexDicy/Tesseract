<script setup lang="ts">
import { computed, ref, useTemplateRef } from "vue"

import AppButton from "@/components/AppButton.vue"
import AppIcon from "@/components/AppIcon.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import AddPlaceForm from "./AddPlaceForm.vue"
import { usePlaces } from "./queries"
import { describePath, pathOf, placesIn } from "./tree"

const { workspaceId } = defineProps<{ workspaceId: string }>()
/** The id of the place, or null if it is unknown. */
const model = defineModel<string | null>({ required: true })

const query = usePlaces(workspaceId)
const places = computed(() => query.data.value ?? [])
const dialog = useTemplateRef("dialog")
const isOpen = ref(false)
/** The place whose contents are shown. */
const openedId = ref<string | null>(null)
const path = computed(() => pathOf(places.value, openedId.value))
const opened = computed(() => path.value.at(-1))

function open() {
  openedId.value = model.value
  isOpen.value = true
  dialog.value?.showModal()
}

function choose(id: string | null) {
  model.value = id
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
        <nav aria-label="Path" class="-mx-1 flex flex-wrap items-center text-sm">
          <button
            type="button"
            class="min-h-9 rounded px-1 text-accent hover:bg-raised"
            @click="openedId = null"
          >
            All places
          </button>
          <template v-for="place in path" :key="place.id">
            <span aria-hidden="true" class="text-muted">›</span>
            <button
              type="button"
              class="min-h-9 rounded px-1 text-accent hover:bg-raised"
              @click="openedId = place.id"
            >
              {{ place.name }}
            </button>
          </template>
        </nav>

        <QueryStatus v-if="!query.data.value" :query />
        <ul v-else class="-mx-2">
          <li v-for="place in placesIn(places, openedId)" :key="place.id">
            <button
              type="button"
              class="flex min-h-12 w-full items-center gap-2 rounded-lg px-2 text-left hover:bg-raised"
              @click="openedId = place.id"
            >
              <span class="min-w-0 grow truncate">{{ place.name }}</span>
              <AppIcon name="next" class="text-muted" />
            </button>
          </li>
        </ul>

        <!-- A new form for each place, so that it starts empty. -->
        <AddPlaceForm
          :key="openedId ?? ''"
          :workspace-id="workspaceId"
          :parent="opened"
          @added="openedId = $event.id"
        />

        <div class="flex flex-wrap justify-end gap-2">
          <AppButton kind="quiet" @click="dialog?.close()">Cancel</AppButton>
          <AppButton v-if="model && !opened" @click="choose(null)">Unknown place</AppButton>
          <AppButton v-if="opened" kind="primary" class="min-w-0" @click="choose(opened.id)">
            <span class="truncate">Choose {{ opened.name }}</span>
          </AppButton>
        </div>
      </div>
    </dialog>
  </Teleport>
</template>
