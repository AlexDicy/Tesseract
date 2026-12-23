import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import type { Note } from "@/api/types"
import { invalidateNotes, notesKey } from "@/notes/queries"

/** What was read from the photos of a note. */
export function useCodes({ workspace_id, id }: Note) {
  return useQuery({
    queryKey: [...notesKey(workspace_id), "codes", id],
    queryFn: () =>
      dataOf(
        api.GET("/api/workspaces/{workspace_id}/records/{record_id}/codes", {
          params: { path: { workspace_id, record_id: id } },
        }),
      ),
    select: ({ codes }) => codes,
  })
}

export function useRemoveCode({ workspace_id, id }: Note) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (codeId: string) =>
      deleted(
        api.DELETE("/api/workspaces/{workspace_id}/records/{record_id}/codes/{code_id}", {
          params: { path: { workspace_id, record_id: id, code_id: codeId } },
        }),
      ),
    onSuccess: () => invalidateNotes(queryClient, workspace_id),
  })
}
