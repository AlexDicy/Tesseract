import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import type { Import } from "@/api/types"

const EXPORT = ["export"]
const IMPORT = ["import"]
/** While the server works on it, in milliseconds. */
const INTERVAL = 1000

export function useExport() {
  return useQuery({
    queryKey: EXPORT,
    queryFn: () => dataOf(api.GET("/api/export")),
    refetchInterval: ({ state }) => state.data?.status === "preparing" && INTERVAL,
  })
}

export function useStartExport() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (body: { id: string; workspace_ids: string[] }) =>
      dataOf(api.POST("/api/export", { body })),
    onSuccess: (data) => queryClient.setQueryData(EXPORT, data),
  })
}

export function useDeleteExport() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      deleted(api.DELETE("/api/export/{export_id}", { params: { path: { export_id: id } } })),
    onSuccess: () => queryClient.setQueryData(EXPORT, null),
  })
}

export const isWorking = (status?: Import["status"]) =>
  status === "checking" || status === "importing"

export function useImport() {
  const queryClient = useQueryClient()
  return useQuery({
    queryKey: IMPORT,
    async queryFn() {
      const before = queryClient.getQueryData<Import | null>(IMPORT)
      const data = await dataOf(api.GET("/api/import"))
      if (before?.status === "importing" && data?.status !== "importing") {
        // Lists, places and workspaces have changed.
        void queryClient.invalidateQueries({
          predicate: ({ queryKey }) => queryKey[0] !== IMPORT[0],
        })
      }
      return data
    },
    refetchInterval: ({ state }) => isWorking(state.data?.status) && INTERVAL,
  })
}

export function useRefreshImport() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries({ queryKey: IMPORT })
}

export interface Destination {
  from_id: string
  /** Null for a new workspace. */
  to_id: string | null
}

export function useStartImport(id: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (workspaces: Destination[]) =>
      dataOf(
        api.POST("/api/import/{import_id}/start", {
          params: { path: { import_id: id } },
          body: { workspaces },
        }),
      ),
    onSuccess: (data) => queryClient.setQueryData(IMPORT, data),
  })
}

export function useRetryImport() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      dataOf(api.POST("/api/import/{import_id}/retry", { params: { path: { import_id: id } } })),
    onSuccess: (data) => queryClient.setQueryData(IMPORT, data),
  })
}

export function useDeleteImport() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      deleted(api.DELETE("/api/import/{import_id}", { params: { path: { import_id: id } } })),
    onSuccess: () => queryClient.setQueryData(IMPORT, null),
  })
}
