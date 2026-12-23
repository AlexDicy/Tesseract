import { ApiError } from "@/api/errors"

import { isConnected, isConnectionLost, whileConnected } from "./connection"
import { type Copy, readCopy } from "./copy"

/** For queries that this device can answer itself. */
export const WITHOUT_CONNECTION = { networkMode: "always" } as const

/** For queries that only read what is on this device. */
export const ON_THIS_DEVICE = { ...WITHOUT_CONNECTION, staleTime: 0, gcTime: 0 } as const

/** Asks Tesseract, or this device while there is no connection. */
export async function orFromCopy<Answer>(
  request: () => Promise<Answer>,
  answer: (copy: Copy) => Answer | undefined,
): Promise<Answer> {
  if (isConnected()) {
    try {
      return await whileConnected(request)
    } catch (error) {
      if (!(await isConnectionLost(error))) throw error
    }
  }
  const copy = await readCopy()
  const found = copy && answer(copy)
  if (found === undefined) throw new ApiError("unreachable")
  return found
}
