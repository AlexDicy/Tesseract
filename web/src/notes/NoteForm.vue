<script setup lang="ts">
import { computed, onMounted, useId, useTemplateRef } from "vue"

import AppButton from "@/components/AppButton.vue"

/** The server's limit for both fields together. */
const MAX_LENGTH = 6000

const { startTyping } = defineProps<{ pending: boolean; startTyping?: boolean }>()
const emit = defineEmits<{ save: [] }>()
const text = defineModel<string>("text", { required: true })
const context = defineModel<string>("context", { required: true })

const contextId = useId()
const textArea = useTemplateRef("textArea")
const length = computed(() => [...text.value.trim()].length + [...context.value.trim()].length)
const isTooLong = computed(() => length.value > MAX_LENGTH)

onMounted(() => {
  if (startTyping) textArea.value?.focus()
})
</script>

<template>
  <form class="space-y-5" @submit.prevent="emit('save')">
    <textarea
      ref="textArea"
      v-model="text"
      required
      :readonly="pending"
      rows="5"
      aria-label="Note"
      placeholder="What do you want to remember?"
      class="field-sizing-content min-h-36 w-full resize-none rounded-lg border border-line bg-transparent p-3 text-lg placeholder:text-muted"
    />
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
      This is {{ length - MAX_LENGTH }} characters too long. Split it into several notes.
    </p>
    <slot />
    <div class="flex items-center gap-2">
      <AppButton
        type="submit"
        kind="primary"
        class="px-6"
        :pending
        :disabled="pending || isTooLong"
      >
        {{ pending ? "Saving…" : "Save" }}
      </AppButton>
      <slot name="actions" />
    </div>
  </form>
</template>
