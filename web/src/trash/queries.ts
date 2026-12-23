import { useInfiniteQuery, useMutation, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import type { Note } from "@/api/types"
import { invalidateNotes, TRASH } from "@/notes/queries"

/** From all workspaces in which the person can restore something. */
export function useTrash() {
  return useInfiniteQuery({
    queryKey: TRASH,
    queryFn: ({ pageParam: after }) =>
      dataOf(api.GET("/api/trash", { params: { query: { after } } })),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (page) => page.next,
    select: ({ pages }) => pages.flatMap((page) => page.records),
  })
}

export function useRestoreNote() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (note: Note) =>
      dataOf(api.POST("/api/workspaces/{workspace_id}/trash/{record_id}/restore", at(note))),
    onSuccess({ workspace_id }) {
      void invalidateNotes(queryClient, workspace_id)
      void queryClient.invalidateQueries({ queryKey: TRASH })
    },
  })
}

export function useDeleteForGood() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (note: Note) =>
      deleted(api.DELETE("/api/workspaces/{workspace_id}/trash/{record_id}", at(note))),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: TRASH }),
  })
}

const at = ({ workspace_id, id }: Note) => ({
  params: { path: { workspace_id, record_id: id } },
})
