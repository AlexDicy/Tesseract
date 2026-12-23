import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import type { Location } from "@/api/types"
import { invalidateNotes } from "@/notes/queries"
import { findPlace } from "@/offline/answers"
import { orFromCopy, WITHOUT_CONNECTION } from "@/offline/or-from-copy"
import { savePlace } from "@/offline/saving"

import { locate } from "./location"
import { type NewPlace, readPlaces } from "./requests"

const placesKey = (workspaceId: string) => ["workspaces", workspaceId, "places"]

export function usePlaces(workspaceId: string) {
  return useQuery({
    queryKey: placesKey(workspaceId),
    queryFn: () =>
      orFromCopy(
        () => readPlaces(workspaceId),
        (copy) => copy.places[workspaceId],
      ),
    ...WITHOUT_CONNECTION,
  })
}

/** For an address that only has the place in it. */
export function useFindPlace(placeId: string) {
  return useQuery({
    queryKey: ["place", placeId],
    queryFn: () =>
      orFromCopy(
        () =>
          dataOf(api.GET("/api/places/{place_id}", { params: { path: { place_id: placeId } } })),
        (copy) => findPlace(copy, placeId),
      ),
    ...WITHOUT_CONNECTION,
  })
}

interface PlaceToAdd extends Omit<NewPlace, "location"> {
  /** Whether the person is there now. */
  isHere: boolean
}

export function useAddPlace(workspaceId: string) {
  return usePlaceMutation(
    workspaceId,
    async ({ isHere, ...place }: PlaceToAdd) =>
      savePlace(workspaceId, { ...place, location: isHere ? await locate() : null }),
    WITHOUT_CONNECTION,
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
  options?: typeof WITHOUT_CONNECTION,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn,
    ...options,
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
