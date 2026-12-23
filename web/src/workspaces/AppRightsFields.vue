<script setup lang="ts">
import type { AppRights } from "@/api/types"
import CheckboxField from "@/components/CheckboxField.vue"

const model = defineModel<AppRights>({ required: true })
const change = (rights: Partial<AppRights>) => (model.value = { ...model.value, ...rights })
</script>

<template>
  <div>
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
      :model-value="model.can_see_photos ?? false"
      label="Can see photos, but not where they were taken"
      @update:model-value="change({ can_see_photos: $event })"
    />
  </div>
</template>
