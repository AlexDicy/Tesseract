import { api, dataOf } from "@/api/client"
import type { Location } from "@/api/types"

export interface NewPlace {
  id: string
  name: string
  parentId: string | null
  location: Location | null
}

export const readPlaces = (workspaceId: string) =>
  dataOf(
    api.GET("/api/workspaces/{workspace_id}/places", {
      params: { path: { workspace_id: workspaceId } },
    }),
  )

export const addPlace = (workspaceId: string, { id, name, parentId, location }: NewPlace) =>
  dataOf(
    api.POST("/api/workspaces/{workspace_id}/places", {
      params: { path: { workspace_id: workspaceId } },
      body: { id, name, parent_id: parentId, location },
    }),
  )
