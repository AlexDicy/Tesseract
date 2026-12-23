import {
  keepPreviousData,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/vue-query"
import { computed, type Ref } from "vue"

import { api, dataOf, deleted } from "@/api/client"
import type { Note } from "@/api/types"

import { type Draft, useDraft } from "./drafts"

const notesKey = (workspaceId: string) => ["workspaces", workspaceId, "notes"]
const noteKey = (workspaceId: string, noteId: string) => [...notesKey(workspaceId), "one", noteId]

export function useRecentNotes(workspaceId: string) {
  return useInfiniteQuery({
    queryKey: [...notesKey(workspaceId), "recent"],
    queryFn: ({ pageParam: after }) =>
      dataOf(
        api.GET("/api/workspaces/{workspace_id}/records", {
          params: { path: { workspace_id: workspaceId }, query: { after } },
        }),
      ),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (page) => page.next,
    select: ({ pages }) => pages.flatMap((page) => page.records),
  })
}

export function useNoteSearch(workspaceId: string, question: Ref<string>) {
  return useQuery({
    queryKey: [...notesKey(workspaceId), "search", question],
    queryFn: ({ signal }) =>
      dataOf(
        api.POST("/api/workspaces/{workspace_id}/search", {
          params: { path: { workspace_id: workspaceId } },
          body: { question: question.value },
          signal,
        }),
      ),
    select: ({ records }) => records,
    enabled: computed(() => question.value !== ""),
    placeholderData: keepPreviousData,
  })
}

export function useNote(workspaceId: string, noteId: string) {
  return useQuery({
    queryKey: noteKey(workspaceId, noteId),
    queryFn: () =>
      dataOf(
        api.GET("/api/workspaces/{workspace_id}/records/{record_id}", {
          params: { path: { workspace_id: workspaceId, record_id: noteId } },
        }),
      ),
  })
}

export function useCreateNote(workspaceId: string, draft: Ref<Draft | undefined>) {
  return useSaveNote(workspaceId, draft, async ({ id, text, context }) => {
    const saved = await dataOf(
      api.POST("/api/workspaces/{workspace_id}/records", {
        params: { path: { workspace_id: workspaceId } },
        body: { id, text, context },
      }),
    )
    // An earlier attempt may have worked without an answer, and the text was changed since.
    return isSaved(saved, { text, context })
      ? saved
      : updateNote(workspaceId, { id, text, context })
  })
}

export function useUpdateNote(workspaceId: string, draft: Ref<Draft | undefined>) {
  return useSaveNote(workspaceId, draft, (changed) => updateNote(workspaceId, changed))
}

function useSaveNote(
  workspaceId: string,
  draft: Ref<Draft | undefined>,
  save: (draft: Draft) => Promise<Note>,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: save,
    onSuccess(note) {
      // Someone may have left the page and typed more in the meantime.
      if (draft.value && isSaved(note, draft.value)) draft.value = undefined
      void queryClient.invalidateQueries({ queryKey: notesKey(workspaceId) })
      queryClient.setQueryData(noteKey(workspaceId, note.id), note)
    },
  })
}

function updateNote(workspaceId: string, { id, text, context }: Draft) {
  return dataOf(
    api.PUT("/api/workspaces/{workspace_id}/records/{record_id}", {
      params: { path: { workspace_id: workspaceId, record_id: id } },
      body: { text, context },
    }),
  )
}

/** The server removes spaces around the text. */
function isSaved(note: Note, { text, context }: Pick<Draft, "text" | "context">): boolean {
  return note.text === text.trim() && (note.context ?? "") === context.trim()
}

export function useDeleteNote(workspaceId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (noteId: string) =>
      deleted(
        api.DELETE("/api/workspaces/{workspace_id}/records/{record_id}", {
          params: { path: { workspace_id: workspaceId, record_id: noteId } },
        }),
      ),
    onSuccess(_, noteId) {
      useDraft(workspaceId, noteId).value = undefined
      const deletedKey = noteKey(workspaceId, noteId)
      void queryClient.invalidateQueries({
        queryKey: notesKey(workspaceId),
        predicate: ({ queryKey }) => queryKey.join() !== deletedKey.join(),
      })
    },
  })
}
