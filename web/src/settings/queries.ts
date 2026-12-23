import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"

import { api, dataOf, deleted } from "@/api/client"
import type { AppRights, NewAccessToken } from "@/api/types"
import { addPasskey, renamePasskeys } from "@/sign-in/passkeys"

const SIGN_INS = ["sign-ins"]
const PEOPLE = ["people"]
const SESSIONS = ["sessions"]
const ACCESS_TOKENS = ["access-tokens"]

export function useMe() {
  return useQuery({ queryKey: ["me"], queryFn: () => dataOf(api.GET("/api/me")) })
}

export function useServerVersion() {
  return useQuery({ queryKey: ["version"], queryFn: () => dataOf(api.GET("/api/version")) })
}

export function useRename() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (name: string) => dataOf(api.PUT("/api/me", { body: { name } })),
    async onSuccess(me) {
      void renamePasskeys(me)
      // Several lists show the name.
      await queryClient.invalidateQueries()
    },
  })
}

export function usePeople() {
  return useQuery({ queryKey: PEOPLE, queryFn: () => dataOf(api.GET("/api/people")) })
}

export function useAddPerson() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (body: { id: string; name: string }) => dataOf(api.POST("/api/people", { body })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PEOPLE }),
  })
}

export function useInvitePerson() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      dataOf(api.POST("/api/people/{user_id}/invitation", { params: { path: { user_id: id } } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PEOPLE }),
  })
}

export function useWithdrawInvitation() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      deleted(api.DELETE("/api/people/{user_id}", { params: { path: { user_id: id } } })),
    // It may have been used in the meantime.
    onSettled: () => queryClient.invalidateQueries({ queryKey: PEOPLE }),
  })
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

export function useAccessTokens() {
  return useQuery({ queryKey: ACCESS_TOKENS, queryFn: () => dataOf(api.GET("/api/access-tokens")) })
}

export function useCreateAccessToken() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ workspaceId, token }: { workspaceId: string; token: NewAccessToken }) =>
      dataOf(
        api.POST("/api/workspaces/{workspace_id}/access-tokens", {
          params: { path: { workspace_id: workspaceId } },
          body: token,
        }),
      ),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ACCESS_TOKENS }),
  })
}

export function useSetAppRights(id: string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (body: AppRights) =>
      api.PUT("/api/access-tokens/{access_token_id}/rights", {
        params: { path: { access_token_id: id } },
        body,
      }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ACCESS_TOKENS }),
  })
}

export function useDeleteAccessToken() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (id: string) =>
      deleted(
        api.DELETE("/api/access-tokens/{access_token_id}", {
          params: { path: { access_token_id: id } },
        }),
      ),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ACCESS_TOKENS }),
  })
}
