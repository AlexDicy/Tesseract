<script setup lang="ts">
import type { AppRights } from "@/api/types"
import CheckboxField from "@/components/CheckboxField.vue"

/** The app needs two workspaces to move something. */
const { canMove } = defineProps<{ canMove: boolean }>()
const model = defineModel<AppRights>({ required: true })
const change = (rights: Partial<AppRights>) => (model.value = { ...model.value, ...rights })
</script>

<template>
  <div class="space-y-1">
    <CheckboxField
      :model-value="model.read_only"
      label="Can only search, not save"
      @update:model-value="change({ read_only: $event })"
    />
    <CheckboxField
      v-if="!model.read_only"
      :model-value="model.can_change_texts ?? false"
      label="Can change what notes and items say. You can restore earlier versions."
      @update:model-value="change({ can_change_texts: $event })"
    />
    <CheckboxField
      v-if="!model.read_only"
      :model-value="model.can_delete_and_restore ?? false"
      label="Can delete notes and items to the trash, and restore them or earlier versions"
      @update:model-value="change({ can_delete_and_restore: $event })"
    />
    <CheckboxField
      v-if="!model.read_only && canMove"
      :model-value="model.can_move ?? false"
      label="Can move notes and items to another workspace, where others may see them"
      @update:model-value="change({ can_move: $event })"
    />
    <CheckboxField
      :model-value="model.can_see_photos ?? false"
      label="Can see photos, but not where they were taken"
      @update:model-value="change({ can_see_photos: $event })"
    />
  </div>
</template>
