<script setup lang="ts">
import { ref } from "vue"

import type { Place } from "@/api/types"
import AppButton from "@/components/AppButton.vue"

import AddPlaceForm from "./AddPlaceForm.vue"

defineProps<{ workspaceId: string; parent: Place }>()

const isAdding = ref(false)
</script>

<template>
  <!-- Stays open, because rooms and shelves are often added one after another. -->
  <AddPlaceForm v-if="isAdding" :workspace-id="workspaceId" :parent start-typing />
  <AppButton v-else kind="quiet" class="-ml-4" @click="isAdding = true">
    Add a place inside
  </AppButton>
</template>
