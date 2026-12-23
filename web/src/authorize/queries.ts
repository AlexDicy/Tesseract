import { useMutation, useQuery } from "@tanstack/vue-query"
import type { LocationQuery } from "vue-router"

import { api, dataOf } from "@/api/client"
import type { AuthorizationRequest } from "@/api/types"
import type { AppAccess } from "@/workspaces/app-access"

/** What the app added to the address. The server checks it. */
const asRequest = (query: LocationQuery) => query as unknown as AuthorizationRequest

export function useAskingApp(query: LocationQuery) {
  return useQuery({
    queryKey: ["authorization", query],
    queryFn: () => dataOf(api.GET("/api/authorization", { params: { query: asRequest(query) } })),
    staleTime: Infinity,
  })
}

/** Leaves the page, back to the app. */
export function useAllowApp(query: LocationQuery) {
  return useMutation({
    mutationFn: async ({ workspaceId, otherWorkspaceIds, readOnly }: AppAccess) => {
      const { url } = await dataOf(
        api.POST("/api/workspaces/{workspace_id}/authorizations", {
          params: { path: { workspace_id: workspaceId }, query: asRequest(query) },
          body: { read_only: readOnly, other_workspace_ids: otherWorkspaceIds },
        }),
      )
      location.assign(url)
    },
  })
}
