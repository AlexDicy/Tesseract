import { MutationCache, QueryCache, QueryClient } from "@tanstack/vue-query"

import { hasCode, isTemporary } from "./api/errors"

const MAX_RETRIES = 4

const growingPause = (failures: number) => 1000 * 2 ** failures

interface Settings {
  onSignedOut: () => void
  retryDelay?: (failures: number) => number
}

/** Repeats what failed for a moment, such as when a phone changes network. */
export function createQueryClient({ onSignedOut, retryDelay = growingPause }: Settings) {
  const onError = (error: Error) => {
    if (hasCode(error, "not_signed_in")) onSignedOut()
  }
  const retry = (failures: number, error: Error) => failures < MAX_RETRIES && isTemporary(error)
  return new QueryClient({
    queryCache: new QueryCache({ onError }),
    mutationCache: new MutationCache({ onError }),
    defaultOptions: {
      queries: { retry, retryDelay, staleTime: 30_000 },
      mutations: { retry, retryDelay },
    },
  })
}
