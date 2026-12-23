<script setup lang="ts">
import { computed, onMounted, ref, useId, useTemplateRef } from "vue"

import AppButton from "@/components/AppButton.vue"
import PhotosField from "@/photos/PhotosField.vue"
import StockField, { hasSamePlaceTwice } from "@/places/StockField.vue"

import type { Fields } from "./drafts"

/** The server's limit for both fields together. */
const MAX_LENGTH = 6000

const { startTyping, newPhotos = undefined } = defineProps<{
  workspaceId: string
  pending: boolean
  startTyping?: boolean
  /** Not uploaded yet. */
  newPhotos?: { id: string; file: File }[]
  /** Whether there is nothing to save yet. */
  unchanged?: boolean
}>()
const emit = defineEmits<{
  save: []
  /** With the id of the place where a photo was taken. */
  recognize: [placeId: string]
}>()
/** For an item, the text is its name. */
const fields = defineModel<Fields>({ required: true })

const field = <Name extends keyof Fields>(name: Name) =>
  computed({
    get: () => fields.value[name],
    set: (value) => (fields.value = { ...fields.value, [name]: value }),
  })
const text = field("text")
const context = field("context")
const stock = field("stock")
const photoIds = field("photoIds")

const contextId = useId()
const textArea = useTemplateRef("textArea")
const length = computed(() => [...text.value.trim()].length + [...context.value.trim()].length)
const isTooLong = computed(() => length.value > MAX_LENGTH)
const isItem = computed(() => stock.value.length > 0)
const isUploading = ref(false)
const isIncomplete = computed(
  () => isTooLong.value || isUploading.value || hasSamePlaceTwice(stock.value),
)

onMounted(() => {
  if (startTyping) textArea.value?.focus()
})
</script>

<template>
  <form class="space-y-5" @submit.prevent="emit('save')">
    <PhotosField
      v-if="isItem"
      v-model="photoIds"
      v-model:uploading="isUploading"
      :workspace-id="workspaceId"
      :first="newPhotos"
      @recognize="emit('recognize', $event)"
    />
    <textarea
      ref="textArea"
      v-model="text"
      required
      :readonly="pending"
      :rows="isItem ? 1 : 5"
      :aria-label="isItem ? 'Name' : 'Note'"
      :placeholder="isItem ? 'What is it?' : 'What do you want to remember?'"
      :class="isItem ? 'min-h-13' : 'min-h-36'"
      class="field-sizing-content w-full resize-none rounded-lg border border-line bg-transparent p-3 text-lg placeholder:text-muted"
    />
    <slot name="similar" />
    <StockField v-if="isItem" v-model="stock" :workspace-id="workspaceId" />
    <div>
      <label :for="contextId" class="block text-sm font-medium">
        More words to find it by <span class="font-normal text-muted">(optional)</span>
      </label>
      <textarea
        :id="contextId"
        v-model="context"
        rows="2"
        :readonly="pending"
        placeholder="What it is for, or what else you might call it"
        class="mt-1.5 field-sizing-content min-h-18 w-full resize-none rounded-lg border border-line bg-transparent p-3 placeholder:text-muted"
      />
    </div>
    <p v-if="isTooLong" role="alert" class="text-danger">
      This is {{ length - MAX_LENGTH }} characters too long.
      {{ isItem ? "Shorten it." : "Split it into several notes." }}
    </p>
    <slot />
    <div class="flex items-center gap-2">
      <AppButton
        type="submit"
        kind="primary"
        class="px-6"
        :pending
        :disabled="pending || unchanged || isIncomplete"
      >
        {{ pending ? "Saving…" : isUploading ? "Uploading photos…" : "Save" }}
      </AppButton>
      <slot name="actions" />
    </div>
  </form>
</template>
