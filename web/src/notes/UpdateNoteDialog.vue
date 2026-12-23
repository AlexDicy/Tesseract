<script setup lang="ts">
import { computed, ref } from "vue"

import type { Note } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import AppDialog from "@/components/AppDialog.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import QueryStatus from "@/components/QueryStatus.vue"

import { useDraft } from "./drafts"
import { addTo, type Fields, fieldsOf, replaceWith } from "./fields"
import NoteForm from "./NoteForm.vue"
import { useNote, useUpdateNote } from "./queries"

const { note, newNote } = defineProps<{ note: Note; newNote: Fields }>()
const emit = defineEmits<{ close: []; updated: [] }>()

const query = useNote(note.workspace_id, note.id)
const update = useUpdateNote(() => query.data.value ?? note, useDraft(note.workspace_id, note.id))

const changed = ref<Fields>()
const fields = computed({
  get: () => changed.value ?? (query.data.value && fieldsOf(query.data.value)),
  set: (fields) => (changed.value = fields),
})

function save() {
  if (fields.value) update.mutate(fields.value, { onSuccess: () => emit("updated") })
}
</script>

<template>
  <AppDialog :open="true" label="Update this note" wide @update:open="emit('close')">
    <h2 class="mb-4 font-semibold">Update this note</h2>
    <div v-if="fields" class="grid gap-6 md:grid-cols-2">
      <section aria-label="Your new text" class="min-w-0">
        <h3 class="mb-1.5 text-sm font-medium">Your new text</h3>
        <div class="rounded-lg bg-raised p-3 wrap-anywhere whitespace-pre-line">
          <p class="text-lg">{{ newNote.text.trim() }}</p>
          <p v-if="newNote.context" class="mt-2 text-muted">{{ newNote.context.trim() }}</p>
        </div>
        <div class="mt-3 flex flex-wrap gap-2">
          <AppButton @click="fields = replaceWith(fields, newNote)">Use the new text</AppButton>
          <AppButton @click="fields = addTo(fields, newNote)">Add it at the end</AppButton>
        </div>
      </section>
      <section aria-label="Saved note" class="min-w-0">
        <h3 class="mb-1.5 text-sm font-medium">Saved note</h3>
        <NoteForm
          v-model="fields"
          :workspace-id="note.workspace_id"
          :pending="update.isPending.value"
          :unchanged="!changed"
          @save="save"
        >
          <p class="text-sm text-muted">What it says now stays in its earlier versions.</p>
          <MutationStatus :mutation="update" />
          <template #actions>
            <AppButton kind="quiet" @click="emit('close')">Cancel</AppButton>
          </template>
        </NoteForm>
      </section>
    </div>
    <QueryStatus v-else :query />
  </AppDialog>
</template>
