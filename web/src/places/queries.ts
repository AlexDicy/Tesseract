import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import { invalidateNotes } from "@/notes/queries"

import { type Location, locate } from "./location"

const placesKey = (workspaceId: string) => ["workspaces", workspaceId, "places"]

export function usePlaces(workspaceId: string) {
  return useQuery({
    queryKey: placesKey(workspaceId),
    queryFn: () =>
      dataOf(
        api.GET("/api/workspaces/{workspace_id}/places", {
          params: { path: { workspace_id: workspaceId } },
        }),
      ),
  })
}

/** For an address that only has the place in it. */
export function useFindPlace(placeId: string) {
  return useQuery({
    queryKey: ["place", placeId],
    queryFn: () =>
      dataOf(api.GET("/api/places/{place_id}", { params: { path: { place_id: placeId } } })),
  })
}

interface NewPlace {
  id: string
  name: string
  parentId: string | null
  /** Whether the person is there now. */
  isHere: boolean
}

export function useAddPlace(workspaceId: string) {
  return usePlaceMutation(workspaceId, async ({ id, name, parentId, isHere }: NewPlace) =>
    dataOf(
      api.POST("/api/workspaces/{workspace_id}/places", {
        params: { path: { workspace_id: workspaceId } },
        body: { id, name, parent_id: parentId, location: isHere ? await locate() : null },
      }),
    ),
  )
}

export function useChangePlace(workspaceId: string, placeId: string) {
  return usePlaceMutation(workspaceId, (change: { name: string; parent_id: string | null }) =>
    dataOf(
      api.PUT("/api/workspaces/{workspace_id}/places/{place_id}", {
        ...at(workspaceId, placeId),
        body: change,
      }),
    ),
  )
}

/** Uses the current location. */
export function useSetPlaceLocation(workspaceId: string, placeId: string) {
  return usePlaceMutation(workspaceId, async () =>
    dataOf(
      api.PUT("/api/workspaces/{workspace_id}/places/{place_id}/location", {
        ...at(workspaceId, placeId),
        body: await locate(),
      }),
    ),
  )
}

export function useForgetPlaceLocation(workspaceId: string, placeId: string) {
  return usePlaceMutation(workspaceId, () =>
    dataOf(
      api.DELETE(
        "/api/workspaces/{workspace_id}/places/{place_id}/location",
        at(workspaceId, placeId),
      ),
    ),
  )
}

export function useRemovePlace(workspaceId: string, placeId: string) {
  return usePlaceMutation(workspaceId, () =>
    deleted(
      api.DELETE("/api/workspaces/{workspace_id}/places/{place_id}", at(workspaceId, placeId)),
    ),
  )
}

/** The id of the known place at a location. */
export async function placeAt(workspaceId: string, location: Location) {
  const known = await dataOf(
    api.POST("/api/workspaces/{workspace_id}/place-at-location", {
      params: { path: { workspace_id: workspaceId } },
      body: location,
    }),
  )
  return known.place_id ?? undefined
}

function usePlaceMutation<Variables, Result>(
  workspaceId: string,
  mutationFn: (variables: Variables) => Promise<Result>,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn,
    // Items are also found by the names of their places. Waits, so that whoever uses the new place
    // finds it in the list.
    onSuccess() {
      void invalidateNotes(queryClient, workspaceId)
      return queryClient.invalidateQueries({ queryKey: placesKey(workspaceId) })
    },
  })
}

const at = (workspaceId: string, placeId: string) => ({
  params: { path: { workspace_id: workspaceId, place_id: placeId } },
})
