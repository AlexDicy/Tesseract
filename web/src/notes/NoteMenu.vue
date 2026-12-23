<script setup lang="ts">
import { computed, ref } from "vue"
import { useRouter } from "vue-router"

import type { Note } from "@/api/types"
import { useGoBack } from "@/components/go-back"
import MenuButton from "@/components/MenuButton.vue"
import MenuItem from "@/components/MenuItem.vue"
import { placeAddress } from "@/places/address"
import { usePlaces } from "@/places/queries"
import { canEdit } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"

import { addressOf } from "./address"
import DeleteDialog from "./DeleteDialog.vue"
import { useDraft } from "./drafts"
import MoveDialog from "./MoveDialog.vue"

const { note } = defineProps<{ note: Note }>()

const router = useRouter()
const goBack = useGoBack()
const { data: workspaces } = useWorkspaces()
const others = computed(
  () => workspaces.value?.filter((other) => other.id !== note.workspace_id && canEdit(other)) ?? [],
)
const { data: places } = usePlaces(note.workspace_id)
const placesOfItem = computed(
  () => places.value?.filter(({ id }) => note.stock.some((stock) => stock.place_id === id)) ?? [],
)
const draft = useDraft(note.workspace_id, note.id)
const isMoving = ref(false)
const isDeleting = ref(false)
</script>

<template>
  <MenuButton label="More actions">
    <MenuItem
      v-for="{ id, name } in placesOfItem"
      :key="id"
      @choose="router.push(placeAddress(note.workspace_id, id))"
    >
      Open {{ name }}
    </MenuItem>
    <MenuItem @choose="router.push(`${addressOf(note)}/versions`)">Earlier versions</MenuItem>
    <MenuItem v-if="others.length > 0" @choose="isMoving = true">Move to workspace…</MenuItem>
    <MenuItem danger @choose="isDeleting = true">Delete</MenuItem>
  </MenuButton>
  <MoveDialog
    v-model:open="isMoving"
    :note
    :workspaces="others"
    :has-unsaved-changes="Boolean(draft)"
    @moved="router.replace(addressOf($event))"
  />
  <DeleteDialog v-model:open="isDeleting" :note @deleted="goBack" />
</template>
