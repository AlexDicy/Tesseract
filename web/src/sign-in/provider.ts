import { useMutation, useQuery } from "@tanstack/vue-query"
import { computed } from "vue"

import { api, dataOf } from "@/api/client"

/** The name of the provider, such as "Google", if one is set up. */
export function useProviderName() {
  const { data } = useQuery({
    queryKey: ["sign-in-options"],
    queryFn: () => dataOf(api.GET("/api/sign-in")),
    staleTime: Infinity,
  })
  return computed(() => data.value?.provider)
}

/** Leaves the page. The provider sends the person back. */
export function useProviderSignIn() {
  return useOpenProvider(() => api.POST("/api/sign-in/provider"))
}

export function useLinkProvider(invitation?: string) {
  return useOpenProvider(() => api.POST("/api/sign-ins/provider", { body: { invitation } }))
}

function useOpenProvider(start: () => Promise<{ data?: { url: string } }>) {
  return useMutation({
    mutationFn: async () => location.assign((await dataOf(start())).url),
  })
}

const FAILURES: Record<string, (account: string) => string> = {
  cancelled: () => "Cancelled. Try again when you're ready.",
  attempt_expired: () => "That took too long. Try again.",
  not_linked: (account) =>
    `This ${account} isn't linked to anyone here. Sign in another way, then link it in the settings.`,
  already_linked: (account) => `This ${account} is already linked to someone.`,
  invitation_expired: () => "This invitation is no longer valid. Ask for a new one.",
}

/** For the `error` that the server adds to the address when it sends someone back. */
export function describeProviderFailure(error: string, provider?: string | null): string {
  const account = provider ? `${provider} account` : "account"
  return FAILURES[error]?.(account) ?? `Continuing with this ${account} failed. Try again.`
}
