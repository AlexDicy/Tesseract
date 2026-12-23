import { onlineManager } from "@tanstack/vue-query"
import { useEventListener } from "@vueuse/core"
import { onScopeDispose, readonly, ref } from "vue"

import { ApiError, isTemporary } from "@/api/errors"

/** A phone can also have a signal without a working connection. All in milliseconds. */
const TIME_LIMIT = 3000
/** After this long without an answer to a request, it is time to check. */
const PATIENCE = 1500
const MAX_PAUSE = 30_000

let checking: Promise<boolean> | undefined
let nextCheck: ReturnType<typeof setTimeout> | undefined
let pause = 1000

// Browsers only know whether there is a network, not whether Tesseract answers.
onlineManager.setEventListener(() => undefined)

export const isConnected = () => onlineManager.isOnline()

/** Whether Tesseract answers now. While it doesn't, this repeats itself. */
export function checkConnection(): Promise<boolean> {
  checking ??= askForAnswer().finally(() => (checking = undefined))
  return checking
}

async function askForAnswer() {
  const signal = AbortSignal.timeout(TIME_LIMIT)
  const answer = await fetch("/api/health", { cache: "no-store", signal }).catch(() => undefined)
  const isAnswering = answer !== undefined && answer.status < 500
  clearTimeout(nextCheck)
  if (isAnswering) pause = 1000
  else {
    nextCheck = setTimeout(checkConnection, pause)
    pause = Math.min(pause * 2, MAX_PAUSE)
  }
  onlineManager.setOnline(isAnswering)
  return isAnswering
}

/** Whether something failed because there is no connection, and not only for a moment. */
export const isConnectionLost = async (error: unknown) =>
  isTemporary(error) && !(isConnected() && (await checkConnection()))

/** Fails when the connection turns out to be lost, long before the request itself gives up. */
export async function whileConnected<Result>(request: () => Promise<Result>): Promise<Result> {
  const slow = setTimeout(checkConnection, PATIENCE)
  let stop = () => {}
  const lost = new Promise<never>((_, reject) => {
    stop = onlineManager.subscribe((isOnline) => {
      if (!isOnline) reject(new ApiError("unreachable"))
    })
  })
  try {
    return await Promise.race([request(), lost])
  } finally {
    clearTimeout(slow)
    stop()
  }
}

export function useConnected() {
  const connected = ref(isConnected())
  onScopeDispose(onlineManager.subscribe((isOnline) => (connected.value = isOnline)))
  return readonly(connected)
}

/** For as long as the page is open. */
export function useConnectionChecks() {
  void checkConnection()
  useEventListener(window, ["online", "offline"], checkConnection)
  useEventListener(document, "visibilitychange", () => {
    if (!document.hidden) void checkConnection()
  })
}
