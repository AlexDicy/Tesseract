<script setup lang="ts">
import { v7 as uuidv7 } from "uuid"
import { computed, onMounted, ref, useTemplateRef } from "vue"

import { describeError, hasCode } from "@/api/errors"
import type { Place } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import CheckboxField from "@/components/CheckboxField.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import TextField from "@/components/TextField.vue"

import { useAddPlace } from "./queries"

const {
  workspaceId,
  parent = undefined,
  startTyping,
} = defineProps<{
  workspaceId: string
  /** The place that the new one is inside. */
  parent?: Place
  startTyping?: boolean
}>()
const emit = defineEmits<{ added: [place: Place] }>()

const add = useAddPlace(workspaceId)
const form = useTemplateRef("form")
onMounted(() => {
  if (startTyping) form.value?.querySelector("input")?.focus()
})
const name = ref("")
const isHere = ref(false)
/** Stays the same if the person tries again, so that only one is added. */
const newPlace = computed(() => ({
  id: uuidv7(),
  name: name.value,
  parentId: parent?.id ?? null,
  isHere: isHere.value && !parent,
}))

const describe = (error: unknown) =>
  hasCode(error, "already_exists")
    ? "There is already a place with this name here."
    : describeError(error)

function save() {
  add.mutate(newPlace.value, {
    onSuccess(place) {
      name.value = ""
      isHere.value = false
      emit("added", place)
    },
  })
}
</script>

<template>
  <form ref="form" class="space-y-2" @submit.prevent="save">
    <div class="flex items-end gap-2">
      <TextField
        v-model="name"
        :label="parent ? `New place in ${parent.name}` : 'New place'"
        :placeholder="parent ? 'Such as a room or shelf' : 'Such as Home'"
        required
        maxlength="64"
        autocomplete="off"
      />
      <AppButton type="submit" :pending="add.isPending.value">Add</AppButton>
    </div>
    <CheckboxField
      v-if="!parent"
      v-model="isHere"
      label="I'm there now. Suggest it when I'm back"
    />
    <MutationStatus :mutation="add" :describe />
  </form>
</template>
