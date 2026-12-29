<script setup lang="ts">
import IconButton from "@/components/IconButton.vue"

import { photoAddress } from "./upload"

defineProps<{ workspaceId: string; id: string; canRemove?: boolean }>()
const emit = defineEmits<{ show: []; remove: [] }>()
</script>

<template>
  <li class="relative">
    <button type="button" aria-label="Show the photo" class="block" @click="emit('show')">
      <img
        :src="photoAddress(workspaceId, id, 'small')"
        alt=""
        class="size-24 rounded-lg bg-raised object-cover"
      />
    </button>
    <IconButton
      v-if="canRemove"
      label="Remove the photo"
      icon="close"
      class="absolute top-1 right-1 size-8! bg-page/85"
      @click="emit('remove')"
    />
  </li>
</template>
