import { useRoute, useRouter } from "vue-router"

const KEY = "invitation"

/**
 * Takes the token out of the address, so that it does not stay in the browser's history. It is
 * needed again if the person comes back from a provider without success.
 */
export function useInvitationToken(): string {
  const route = useRoute()
  const router = useRouter()
  if (route.hash) {
    sessionStorage.setItem(KEY, route.hash.slice(1))
    void router.replace({ query: route.query })
  }
  return sessionStorage.getItem(KEY) ?? ""
}
