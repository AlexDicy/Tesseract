<script setup lang="ts">
import { ref } from "vue"

import { describeNameError } from "@/api/errors"
import AppButton from "@/components/AppButton.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import TextField from "@/components/TextField.vue"

import { useRename } from "./queries"

const { current } = defineProps<{ current: string }>()

const rename = useRename()
const name = ref(current)
</script>

<template>
  <form
    class="flex items-end gap-2"
    @submit.prevent="rename.mutate(name, { onSuccess: (me) => (name = me.name) })"
  >
    <TextField v-model="name" label="Your name" required maxlength="64" autocomplete="off" />
    <AppButton
      type="submit"
      :pending="rename.isPending.value"
      :disabled="rename.isPending.value || name.trim() === current"
    >
      Change
    </AppButton>
  </form>
  <MutationStatus :mutation="rename" :describe="describeNameError" />
  <p class="text-sm text-muted">Others use it to share workspaces with you.</p>
</template>
