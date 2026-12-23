<script setup lang="ts">
import { refDebounced } from "@vueuse/core"
import { computed, ref } from "vue"

import AppButton from "@/components/AppButton.vue"
import AppIcon from "@/components/AppIcon.vue"
import IconButton from "@/components/IconButton.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { canEdit, useWorkspace } from "@/workspaces/current-workspace"
import WorkspaceSwitcher from "@/workspaces/WorkspaceSwitcher.vue"

import { useDraft } from "./drafts"
import NoteList from "./NoteList.vue"
import { useNoteSearch, useRecentNotes } from "./queries"
import SearchBox from "./SearchBox.vue"

const TYPING_PAUSE = 300

const workspace = useWorkspace()
const typed = ref("")
const question = refDebounced(
  computed(() => typed.value.trim()),
  TYPING_PAUSE,
)
const recent = useRecentNotes(workspace.value.id)
const search = useNoteSearch(workspace.value.id, question)
const draft = useDraft(workspace.value.id)
</script>

<template>
  <div class="mx-auto flex min-h-dvh max-w-2xl flex-col px-4">
    <header class="-mr-2.5 flex h-16 items-center gap-3">
      <AppIcon name="tesseract" />
      <WorkspaceSwitcher class="mr-auto" />
      <IconButton label="Settings" icon="settings" to="/settings" />
    </header>

    <main class="flex grow flex-col">
      <SearchBox v-model="typed" />

      <section v-if="question" aria-label="Closest notes" class="mt-6 grow">
        <p class="text-sm text-muted">Closest matches</p>
        <NoteList
          v-if="search.data.value"
          :notes="search.data.value"
          :class="{ 'opacity-50': search.isPlaceholderData.value }"
        />
        <QueryStatus v-else :query="search" />
      </section>

      <section v-else aria-label="Newest notes" class="mt-6 grow">
        <template v-if="recent.data.value">
          <NoteList :notes="recent.data.value" />
          <AppButton
            v-if="recent.hasNextPage.value"
            class="mt-4 w-full"
            :pending="recent.isFetchingNextPage.value"
            @click="recent.fetchNextPage()"
          >
            Show older notes
          </AppButton>
          <p v-if="recent.data.value.length === 0" class="text-muted">
            Nothing here yet. Save something you'll want to find again, such as where the spare keys
            are.
          </p>
        </template>
        <QueryStatus v-else :query="recent" />
      </section>

      <RouterLink
        v-if="canEdit(workspace)"
        to="/notes/new"
        class="sticky bottom-[calc(1.25rem+env(safe-area-inset-bottom))] mt-6 mb-5 flex h-13 items-center gap-2 self-end rounded-full bg-ink pr-6 pl-5 font-medium text-page shadow-lg"
      >
        <AppIcon name="plus" />
        {{ draft ? "Continue note" : "New note" }}
      </RouterLink>
    </main>
  </div>
</template>
