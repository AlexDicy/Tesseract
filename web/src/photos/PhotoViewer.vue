<script setup lang="ts">
import { nextTick, useTemplateRef, watch } from "vue"

import IconButton from "@/components/IconButton.vue"

import { photoAddress } from "./upload"

const { ids } = defineProps<{ workspaceId: string; ids: string[] }>()
/** The id of the photo on the screen, or nothing while this is closed. */
const shown = defineModel<string>()

const dialog = useTemplateRef("dialog")
const strip = useTemplateRef("strip")

watch(shown, async (id) => {
  if (!id) return
  dialog.value?.showModal()
  await nextTick()
  if (strip.value) strip.value.scrollLeft = ids.indexOf(id) * strip.value.clientWidth
})

const go = (steps: number) =>
  strip.value?.scrollBy({ left: steps * strip.value.clientWidth, behavior: "smooth" })

/** The large photo is not on this device when there is no connection. */
const showSmall = (event: Event, address: string) =>
  ((event.target as HTMLImageElement).src = address)
</script>

<template>
  <dialog
    ref="dialog"
    aria-label="Photos"
    class="m-0 h-dvh max-h-none w-screen max-w-none bg-page text-ink"
    @close="shown = undefined"
    @keydown.left.prevent="go(-1)"
    @keydown.right.prevent="go(1)"
  >
    <template v-if="shown">
      <ul
        ref="strip"
        class="flex size-full snap-x snap-mandatory [scrollbar-width:none] overflow-x-auto"
      >
        <li v-for="(id, index) in ids" :key="id" class="size-full shrink-0 snap-center">
          <img
            :src="photoAddress(workspaceId, id, 'large')"
            :alt="`Photo ${index + 1} of ${ids.length}`"
            class="size-full object-contain"
            @error.once="showSmall($event, photoAddress(workspaceId, id, 'small'))"
          />
        </li>
      </ul>
      <IconButton
        label="Close"
        icon="close"
        class="absolute top-3 right-3 bg-page/85"
        @click="dialog?.close()"
      />
      <!-- Touch screens swipe. -->
      <div v-if="ids.length > 1" class="hidden pointer-fine:block">
        <IconButton
          label="Previous photo"
          icon="back"
          class="absolute top-1/2 left-3 bg-page/85"
          @click="go(-1)"
        />
        <IconButton
          label="Next photo"
          icon="forward"
          class="absolute top-1/2 right-3 bg-page/85"
          @click="go(1)"
        />
      </div>
    </template>
  </dialog>
</template>
