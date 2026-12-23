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

import { type Draft, type Fields, isSaved, useDraft } from "./drafts"

const notesKey = (workspaceId: string) => ["workspaces", workspaceId, "notes"]
const noteKey = (workspaceId: string, noteId: string) => [...notesKey(workspaceId), "one", noteId]

/** With a place, only the items in it. */
export function useRecentNotes(workspaceId: string, placeId?: string) {
  return useInfiniteQuery({
    queryKey: [...notesKey(workspaceId), "recent", placeId],
    queryFn: ({ pageParam: after }) =>
      dataOf(
        api.GET("/api/workspaces/{workspace_id}/records", {
          params: { path: { workspace_id: workspaceId }, query: { after, place_id: placeId } },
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

/** What to save, with its id. */
interface Change extends Fields {
  id: string
}

export function useCreateNote(workspaceId: string, draft: Ref<Draft | undefined>) {
  return useSaveNote(workspaceId, draft, async (change) => {
    const saved = await dataOf(
      api.POST("/api/workspaces/{workspace_id}/records", {
        params: { path: { workspace_id: workspaceId } },
        body: { id: change.id, ...bodyOf(change) },
      }),
    )
    // An earlier attempt may have worked without an answer, and the text was changed since.
    return isSaved(saved, change) ? saved : updateNote(workspaceId, change)
  })
}

export function useUpdateNote(workspaceId: string, draft: Ref<Draft | undefined>) {
  return useSaveNote(workspaceId, draft, (change) => updateNote(workspaceId, change))
}

function useSaveNote(
  workspaceId: string,
  draft: Ref<Draft | undefined>,
  save: (change: Change) => Promise<Note>,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: save,
    onSuccess(note) {
      // Someone may have left the page and typed more in the meantime.
      if (draft.value && isSaved(note, draft.value.fields)) draft.value = undefined
      void queryClient.invalidateQueries({ queryKey: notesKey(workspaceId) })
      queryClient.setQueryData(noteKey(workspaceId, note.id), note)
    },
  })
}

function updateNote(workspaceId: string, change: Change) {
  return dataOf(
    api.PUT("/api/workspaces/{workspace_id}/records/{record_id}", {
      params: { path: { workspace_id: workspaceId, record_id: change.id } },
      body: bodyOf(change),
    }),
  )
}

const bodyOf = ({ text, context, stock, photoIds }: Fields) => ({
  text,
  context,
  stock,
  photo_ids: photoIds,
})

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
