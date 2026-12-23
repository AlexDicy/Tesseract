import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import type { Role } from "@/api/types"
import { orFromCopy, WITHOUT_CONNECTION } from "@/offline/or-from-copy"

const WORKSPACES = ["workspaces"]

export function useWorkspaces() {
  return useQuery({
    queryKey: WORKSPACES,
    queryFn: () =>
      orFromCopy(
        () => dataOf(api.GET("/api/workspaces")),
        (copy) => copy.workspaces,
      ),
    ...WITHOUT_CONNECTION,
  })
}

export function useCreateWorkspace() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (body: { id: string; name: string }) =>
      dataOf(api.POST("/api/workspaces", { body })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: WORKSPACES, exact: true }),
  })
}

export function useMembers(workspaceId: string) {
  return useQuery({
    queryKey: membersKey(workspaceId),
    queryFn: () =>
      dataOf(
        api.GET("/api/workspaces/{workspace_id}/members", {
          params: { path: { workspace_id: workspaceId } },
        }),
      ),
  })
}

export function useShareWorkspace(workspaceId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ userName, role }: { userName: string; role: Role }) =>
      api.POST("/api/workspaces/{workspace_id}/members", {
        params: { path: { workspace_id: workspaceId } },
        body: { user_name: userName, role },
      }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: membersKey(workspaceId) }),
  })
}

export function useRemoveMember(workspaceId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (userId: string) =>
      deleted(
        api.DELETE("/api/workspaces/{workspace_id}/members/{user_id}", {
          params: { path: { workspace_id: workspaceId, user_id: userId } },
        }),
      ),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: membersKey(workspaceId) }),
  })
}

const membersKey = (workspaceId: string) => [...WORKSPACES, workspaceId, "members"]
