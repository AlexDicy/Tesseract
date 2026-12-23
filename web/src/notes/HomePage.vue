<script setup lang="ts">
import { computed, ref } from "vue"

import { afterTyping } from "@/components/after-typing"
import AppIcon from "@/components/AppIcon.vue"
import IconButton from "@/components/IconButton.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import SharedList from "@/sharing/SharedList.vue"
import { canEdit, useWorkspace } from "@/workspaces/current-workspace"
import { useWorkspaces } from "@/workspaces/queries"
import WorkspaceSwitcher from "@/workspaces/WorkspaceSwitcher.vue"

import { useDraft } from "./drafts"
import NoteList from "./NoteList.vue"
import { useNoteSearch } from "./queries"
import RecentNotes from "./RecentNotes.vue"
import SearchBox from "./SearchBox.vue"
import SearchScope from "./SearchScope.vue"

const workspace = useWorkspace()
const { data: workspaces } = useWorkspaces()
const typed = ref("")
const question = afterTyping(() => typed.value)
const scope = ref("")
const search = useNoteSearch(scope, question)
const noteDraft = useDraft(workspace.value.id, "new")
const itemDraft = useDraft(workspace.value.id, "new-item")
const newLinks = computed(() => [
  { to: "/items/new", label: itemDraft.value ? "Continue item" : "New item" },
  { to: "/notes/new", label: noteDraft.value ? "Continue note" : "New note" },
])
</script>

<template>
  <div class="mx-auto flex min-h-dvh max-w-2xl flex-col px-4">
    <header class="-mr-2.5 flex h-16 items-center gap-3">
      <AppIcon name="tesseract" />
      <WorkspaceSwitcher class="mr-auto" />
      <IconButton label="Places" icon="pin" to="/places" />
      <IconButton label="Settings" icon="settings" to="/settings" />
    </header>

    <main class="flex grow flex-col">
      <SearchBox v-model="typed" />

      <section v-if="question" aria-label="Closest matches" class="mt-3 grow">
        <div class="flex min-h-11 items-center justify-between gap-3 text-sm text-muted">
          <p>Closest matches</p>
          <SearchScope v-model="scope" />
        </div>
        <NoteList
          v-if="search.data.value"
          :notes="search.data.value"
          :show-workspace="workspaces && workspaces.length > 1"
          :class="{ 'opacity-50': search.isPlaceholderData.value }"
        />
        <QueryStatus v-else :query="search" />
      </section>

      <template v-else>
        <SharedList />
        <section aria-label="Newest notes and items" class="mt-6 grow">
          <RecentNotes :workspace-id="workspace.id">
            <p class="text-muted">
              Nothing here yet. Save something you'll want to find again, such as where the spare
              keys are, or an item with a photo and its place.
            </p>
          </RecentNotes>
        </section>
      </template>

      <nav
        v-if="canEdit(workspace)"
        aria-label="New"
        class="sticky bottom-[calc(1.25rem+env(safe-area-inset-bottom))] mt-6 mb-5 flex gap-2 self-end"
      >
        <RouterLink
          v-for="{ to, label } in newLinks"
          :key="to"
          :to
          class="flex h-13 items-center gap-2 rounded-full bg-ink pr-6 pl-5 font-medium text-page shadow-lg"
        >
          <AppIcon name="plus" />
          {{ label }}
        </RouterLink>
      </nav>
    </main>
  </div>
</template>
