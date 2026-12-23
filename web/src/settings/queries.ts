import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import { addPasskey } from "@/sign-in/passkeys"

const SIGN_INS = ["sign-ins"]
const SESSIONS = ["sessions"]

export function useMe() {
  return useQuery({ queryKey: ["me"], queryFn: () => dataOf(api.GET("/api/me")) })
}

export function useSignIns() {
  return useQuery({ queryKey: SIGN_INS, queryFn: () => dataOf(api.GET("/api/sign-ins")) })
}

export function useAddPasskey() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (name: string) => addPasskey(name),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: SIGN_INS }),
    retry: false,
  })
}

export function useRemoveSignIn() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      deleted(api.DELETE("/api/sign-ins/{sign_in_id}", { params: { path: { sign_in_id: id } } })),
    // Also ends the sessions that were started with it, maybe this one.
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: SIGN_INS }),
        queryClient.invalidateQueries({ queryKey: SESSIONS }),
      ]),
  })
}

export function useSessions() {
  return useQuery({ queryKey: SESSIONS, queryFn: () => dataOf(api.GET("/api/sessions")) })
}

export function useEndSession() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      deleted(api.DELETE("/api/sessions/{session_id}", { params: { path: { session_id: id } } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: SESSIONS }),
  })
}
