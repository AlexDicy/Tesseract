<script setup lang="ts">
import { ref } from "vue"

import type { Place } from "@/api/types"
import AppDialog from "@/components/AppDialog.vue"
import { useGoBack } from "@/components/go-back"
import MenuButton from "@/components/MenuButton.vue"
import MenuItem from "@/components/MenuItem.vue"

import PlaceSettings from "./PlaceSettings.vue"

defineProps<{ workspaceId: string; place: Place; places: Place[] }>()

const goBack = useGoBack()
const isEditing = ref(false)
</script>

<template>
  <MenuButton label="More actions">
    <MenuItem @choose="isEditing = true">Edit place…</MenuItem>
  </MenuButton>
  <AppDialog v-model:open="isEditing" :label="`Edit ${place.name}`">
    <PlaceSettings
      v-if="isEditing"
      :workspace-id="workspaceId"
      :place
      :places
      @saved="isEditing = false"
      @removed="goBack"
    />
  </AppDialog>
</template>
