<script setup lang="ts">
import { computed, ref } from "vue"

import { afterTyping } from "@/components/after-typing"
import AppIcon from "@/components/AppIcon.vue"
import FloatingLinks from "@/components/FloatingLinks.vue"
import IconButton from "@/components/IconButton.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { useConnected } from "@/offline/connection"
import UnsentList from "@/offline/UnsentList.vue"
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
const connected = useConnected()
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
          <p>{{ connected ? "Closest matches" : "Matching words" }}</p>
          <SearchScope v-model="scope" />
        </div>
        <NoteList
          v-if="search.data.value"
          :notes="search.data.value"
          :show-workspace="workspaces && workspaces.length > 1"
          :class="{ 'opacity-50': search.isPlaceholderData.value }"
        />
        <QueryStatus v-else :query="search" />
        <p v-if="!connected && search.data.value?.length === 0">
          Nothing here has these words. Tesseract can only search by meaning when there is a
          connection.
        </p>
      </section>

      <template v-else>
        <UnsentList />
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

      <FloatingLinks v-if="canEdit(workspace)" :links="newLinks" class="mb-5" />
    </main>
  </div>
</template>
