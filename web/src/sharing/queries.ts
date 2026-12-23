import { useQuery, useQueryClient } from "@tanstack/vue-query"
import { v5 as uuidv5 } from "uuid"

import { listShared, readShared, removeShared, type Shared } from "./inbox"

const INBOX = ["shared"]
/** It is on this device, so it can be read without a connection. */
const LOCAL = { networkMode: "always", staleTime: 0, gcTime: 0 } as const

export function useSharedList() {
  return useQuery({ queryKey: [...INBOX, "list"], queryFn: listShared, ...LOCAL })
}

/** `null` if it was already saved or discarded. */
export function useShared(id: string) {
  return useQuery({ queryKey: [...INBOX, id], queryFn: () => readShared(id), ...LOCAL })
}

export function useForgetShared() {
  const queryClient = useQueryClient()
  return async (id: string) => {
    await removeShared(id)
    await queryClient.invalidateQueries({ queryKey: [...INBOX, "list"] })
  }
}

/** An upload belongs to one workspace, so the same photo needs another id in each. */
export const photosFor = (workspaceId: string, shared?: Shared) =>
  shared?.photos.map(({ id, file }) => ({ id: uuidv5(workspaceId, id), file }))
