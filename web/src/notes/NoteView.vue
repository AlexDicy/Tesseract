<script setup lang="ts">
import { computed, ref } from "vue"
import { useRouter } from "vue-router"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import LinkedText from "@/components/LinkedText.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import { useUnsentNote } from "@/offline/queries"
import UnsentNotice from "@/offline/UnsentNotice.vue"
import PhotoCodes from "@/photos/PhotoCodes.vue"
import PhotoTile from "@/photos/PhotoTile.vue"
import PhotoViewer from "@/photos/PhotoViewer.vue"
import StockCounter from "@/places/StockCounter.vue"
import StockLines from "@/places/StockLines.vue"

import { editorOf } from "./address"
import { useCounting } from "./counting"
import { useDraft } from "./drafts"

const { note } = defineProps<{ note: Note; editable: boolean }>()

const router = useRouter()
const shownPhoto = ref<string>()
const draft = useDraft(note.workspace_id, note.id)
const { data: unsent } = useUnsentNote(note.id)
const { stock, update } = useCounting(() => note)
/** Until then, the person has to finish what they began. */
const isUnfinished = computed(() => draft.value || unsent.value?.problem)
</script>

<template>
  <div class="space-y-5">
    <div v-if="draft" role="status" class="rounded-lg bg-raised p-3">
      <p>You have changes that aren't saved.</p>
      <div class="mt-2 -ml-4 flex flex-wrap">
        <AppButton kind="quiet" @click="router.push(editorOf(note))">Continue editing</AppButton>
        <AppButton kind="quiet" @click="draft = undefined">Discard changes</AppButton>
      </div>
    </div>
    <UnsentNotice v-if="unsent" :unsent />

    <ul v-if="note.photo_ids.length > 0" class="flex flex-wrap gap-2">
      <PhotoTile
        v-for="id in note.photo_ids"
        :id
        :key="id"
        :workspace-id="note.workspace_id"
        @show="shownPhoto = id"
      />
    </ul>
    <PhotoViewer v-model="shownPhoto" :workspace-id="note.workspace_id" :ids="note.photo_ids" />

    <LinkedText :text="note.text" class="text-lg" />
    <template v-if="note.stock.length > 0">
      <div v-if="editable && !isUnfinished">
        <StockCounter v-model="stock" :workspace-id="note.workspace_id" />
        <MutationStatus :mutation="update" class="mt-2" />
      </div>
      <StockLines v-else :stock="note.stock" :workspace-id="note.workspace_id" linked />
    </template>
    <LinkedText v-if="note.context" :text="note.context" class="text-muted" />

    <PhotoCodes v-if="note.photo_ids.length > 0" :note :can-remove="editable" class="pt-3" />
  </div>
</template>
