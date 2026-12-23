import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import type { Role } from "@/api/types"

const WORKSPACES = ["workspaces"]

export function useWorkspaces() {
  return useQuery({
    queryKey: WORKSPACES,
    queryFn: () => dataOf(api.GET("/api/workspaces")),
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
      api.PUT("/api/workspaces/{workspace_id}/members/{user_name}", {
        params: { path: { workspace_id: workspaceId, user_name: userName } },
        body: { role },
      }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: membersKey(workspaceId) }),
  })
}

export function useRemoveMember(workspaceId: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (userName: string) =>
      deleted(
        api.DELETE("/api/workspaces/{workspace_id}/members/{user_name}", {
          params: { path: { workspace_id: workspaceId, user_name: userName } },
        }),
      ),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: membersKey(workspaceId) }),
  })
}

const membersKey = (workspaceId: string) => [...WORKSPACES, workspaceId, "members"]
