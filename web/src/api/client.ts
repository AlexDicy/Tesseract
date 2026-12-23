import createClient from "openapi-fetch"

import { ApiError, errorOf, hasCode } from "./errors"
import type { paths } from "./schema"

/** A little longer than the server's own limit of 45 seconds. */
const TIME_LIMIT = 50_000

export const api = createClient<paths>({
  baseUrl: location.origin,
  fetch: (request) =>
    fetch(request, { signal: AbortSignal.any([request.signal, AbortSignal.timeout(TIME_LIMIT)]) }),
})

api.use({
  async onResponse({ response }) {
    if (!response.ok) throw await errorOf(response)
  },
  onError: () => new ApiError("unreachable"),
})

/** The body of an answer. Failures have already been thrown as an `ApiError`. */
export async function dataOf<Data>(request: Promise<{ data?: Data }>): Promise<Data> {
  return (await request).data as Data
}

/** A repeated deletion answers `not_found`, which means that it worked. */
export async function deleted(request: Promise<unknown>): Promise<void> {
  await request.catch((error: unknown) => {
    if (!hasCode(error, "not_found")) throw error
  })
}
