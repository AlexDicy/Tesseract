import {
  keepPreviousData,
  queryOptions,
  type QueryClient,
  useInfiniteQuery,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/vue-query"
import { computed, type Ref } from "vue"

import { api, dataOf, deleted } from "@/api/client"
import type { Note, Stock } from "@/api/types"
import * as answers from "@/offline/answers"
import { orFromCopy, WITHOUT_CONNECTION } from "@/offline/or-from-copy"
import { UNSENT } from "@/offline/queries"
import { saveNote } from "@/offline/saving"
import { findUnsentNote, noteOf } from "@/offline/unsent"

import { type Draft, useDraft } from "./drafts"
import { type Fields, fieldsOf, isSaved } from "./fields"
import { readNote } from "./requests"

const SEARCH = ["search"]
export const TRASH = ["trash"]
export const notesKey = (workspaceId: string) => ["workspaces", workspaceId, "notes"]
const noteKey = (workspaceId: string, noteId: string) => [...notesKey(workspaceId), "one", noteId]

/** Every search can contain notes of any workspace. */
export const invalidateNotes = (queryClient: QueryClient, workspaceId: string, except?: string[]) =>
  Promise.all([
    queryClient.invalidateQueries({ queryKey: UNSENT }),
    queryClient.invalidateQueries({ queryKey: SEARCH }),
    queryClient.invalidateQueries({
      queryKey: notesKey(workspaceId),
      predicate: ({ queryKey }) => queryKey.join() !== except?.join(),
    }),
  ])

/** With a place, only the items in it. */
export function useRecentNotes(workspaceId: string, placeId?: string) {
  return useInfiniteQuery({
    queryKey: [...notesKey(workspaceId), "recent", placeId],
    queryFn: ({ pageParam: after }) =>
      orFromCopy(
        () =>
          dataOf(
            api.GET("/api/workspaces/{workspace_id}/records", {
              params: { path: { workspace_id: workspaceId }, query: { after, place_id: placeId } },
            }),
          ),
        (copy) => answers.recentNotes(copy, workspaceId, placeId, after),
      ),
    ...WITHOUT_CONNECTION,
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (page) => page.next,
    select: ({ pages }) => pages.flatMap((page) => page.records),
  })
}

/** How many different items are in each place and in the places inside it. */
export function useItemCounts(workspaceId: string) {
  return useQuery({
    queryKey: [...notesKey(workspaceId), "item counts"],
    queryFn: () =>
      orFromCopy(
        () =>
          dataOf(
            api.GET("/api/workspaces/{workspace_id}/item-counts", {
              params: { path: { workspace_id: workspaceId } },
            }),
          ),
        (copy) => answers.itemCounts(copy, workspaceId),
      ),
    ...WITHOUT_CONNECTION,
    select: (counts) => new Map(counts.map(({ place_id, items }) => [place_id, items])),
  })
}

/** Without a workspace, searches all of them. */
export function useNoteSearch(workspaceId: Ref<string>, question: Ref<string>) {
  return useQuery({
    queryKey: [...SEARCH, workspaceId, question],
    queryFn: ({ signal }) => {
      const body = { question: question.value }
      const path = { workspace_id: workspaceId.value }
      return orFromCopy(
        () =>
          dataOf(
            path.workspace_id
              ? api.POST("/api/workspaces/{workspace_id}/search", {
                  params: { path },
                  body,
                  signal,
                })
              : api.POST("/api/search", { body, signal }),
          ),
        (copy) => answers.search(copy, body.question, path.workspace_id),
      )
    },
    ...WITHOUT_CONNECTION,
    enabled: computed(() => question.value !== ""),
    placeholderData: keepPreviousData,
  })
}

/** Items in any workspace that may be the same as a new one. */
export function useSimilarItems(name: Ref<string>) {
  return useQuery({
    queryKey: [...SEARCH, "similar items", name],
    queryFn: ({ signal }) => {
      const body = { name: name.value, limit: 3 }
      return orFromCopy(
        () => dataOf(api.POST("/api/similar-items", { body, signal })),
        (copy) => answers.similarItems(copy, body.name),
      )
    },
    ...WITHOUT_CONNECTION,
    select: ({ records }) => records,
    enabled: computed(() => name.value !== ""),
    placeholderData: keepPreviousData,
  })
}

/** Notes in any workspace that may be about the same thing as a new one. */
export function useSimilarNotes(text: Ref<string>) {
  return useQuery({
    queryKey: [...SEARCH, "similar notes", text],
    queryFn: ({ signal }) => {
      const body = { text: text.value, limit: 3 }
      return dataOf(api.POST("/api/similar-notes", { body, signal }))
    },
    select: ({ records }) => records,
    enabled: computed(() => text.value !== ""),
    placeholderData: keepPreviousData,
  })
}

const noteQuery = (workspaceId: string, noteId: string) =>
  queryOptions({
    queryKey: noteKey(workspaceId, noteId),
    queryFn: async () => {
      const unsent = await findUnsentNote(noteId)
      if (unsent) return noteOf(unsent)
      return orFromCopy(
        () => readNote(workspaceId, noteId),
        (copy) => answers.findNote(copy, workspaceId, noteId),
      )
    },
    ...WITHOUT_CONNECTION,
  })

export const useNote = (workspaceId: string, noteId: string) =>
  useQuery(noteQuery(workspaceId, noteId))

export function useCreateNote(
  workspaceId: string,
  draft: Ref<Draft | undefined>,
  onSaved: () => void,
) {
  const save = ({ id, fields }: { id: string; fields: Fields }) =>
    saveNote({ id, workspaceId, fields })
  return useSaveNote(workspaceId, draft, save, onSaved)
}

/** `note` is what the person saw before the change. */
export function useUpdateNote(note: () => Note, draft: Ref<Draft | undefined>) {
  const { id, workspace_id: workspaceId } = note()
  const save = (fields: Fields) => saveNote({ id, workspaceId, original: note(), fields })
  return useSaveNote(workspaceId, draft, save)
}

/** Only changes the counts, also if someone else changed the rest in the meantime. */
export function useUpdateStock({ id, workspace_id: workspaceId }: Note) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async (stock: Stock[]) => {
      const original = await queryClient.fetchQuery({
        ...noteQuery(workspaceId, id),
        staleTime: 0,
      })
      return saveNote({ id, workspaceId, original, fields: { ...fieldsOf(original), stock } })
    },
    ...WITHOUT_CONNECTION,
    // One after the other, so that the last count wins.
    scope: { id },
    onSuccess(note) {
      queryClient.setQueryData(noteKey(workspaceId, id), note)
      void invalidateNotes(queryClient, workspaceId)
    },
  })
}

function useSaveNote<Change>(
  workspaceId: string,
  draft: Ref<Draft | undefined>,
  save: (change: Change) => Promise<Note>,
  onSaved = () => {},
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: save,
    ...WITHOUT_CONNECTION,
    onSuccess(note) {
      // Someone may have left the page and typed more in the meantime.
      if (!draft.value || isSaved(note, draft.value.fields)) {
        draft.value = undefined
        onSaved()
      }
      void invalidateNotes(queryClient, workspaceId)
      queryClient.setQueryData(noteKey(workspaceId, note.id), note)
    },
  })
}

export function useVersions(workspaceId: string, noteId: string) {
  return useQuery({
    queryKey: [...noteKey(workspaceId, noteId), "versions"],
    queryFn: () =>
      dataOf(
        api.GET("/api/workspaces/{workspace_id}/records/{record_id}/versions", {
          params: { path: { workspace_id: workspaceId, record_id: noteId } },
        }),
      ),
  })
}

export function useRestoreVersion(workspaceId: string, noteId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (versionId: string) =>
      dataOf(
        api.POST(
          "/api/workspaces/{workspace_id}/records/{record_id}/versions/{version_id}/restore",
          {
            params: {
              path: { workspace_id: workspaceId, record_id: noteId, version_id: versionId },
            },
          },
        ),
      ),
    onSuccess(note) {
      queryClient.setQueryData(noteKey(workspaceId, noteId), note)
      // Places that were removed since then are added again.
      void queryClient.invalidateQueries({ queryKey: ["workspaces", workspaceId] })
      void queryClient.invalidateQueries({ queryKey: SEARCH })
    },
  })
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
      void invalidateNotes(queryClient, workspaceId, noteKey(workspaceId, noteId))
      void queryClient.invalidateQueries({ queryKey: TRASH })
    },
  })
}

export function useMoveNote({ id, workspace_id }: Note) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (workspaceId: string) =>
      dataOf(
        api.POST("/api/workspaces/{workspace_id}/records/{record_id}/move", {
          params: { path: { workspace_id, record_id: id } },
          body: { workspace_id: workspaceId },
        }),
      ),
    onSuccess(moved) {
      queryClient.setQueryData(noteKey(moved.workspace_id, id), moved)
      void invalidateNotes(queryClient, workspace_id, noteKey(workspace_id, id))
      // Its places may be new there.
      void queryClient.invalidateQueries({ queryKey: ["workspaces", moved.workspace_id] })
    },
  })
}
