import { useQueryClient } from "@tanstack/vue-query"
import { useDebounceFn, useEventListener, useTimeoutFn } from "@vueuse/core"
import { onScopeDispose, watch } from "vue"

import { hasCode } from "@/api/errors"
import { draftPhotos } from "@/notes/drafts"

import { isConnected, isConnectionLost, useConnected } from "./connection"
import { refreshCopy } from "./copy"
import { refreshPhotoCopies } from "./photo-copies"
import { SEND, sendAll } from "./sending"
import { readUnsent } from "./unsent"
import { forgetUnusedPhotos } from "./unsent-photos"

/** After a change, others often follow. In milliseconds. */
const PAUSE = 500
const PAUSE_AFTER_FAILURE = 30_000

/** For as long as the page is open, sends what is waiting and keeps the copy up to date. */
export function useSync() {
  const queryClient = useQueryClient()
  const connected = useConnected()
  const later = useTimeoutFn(() => sync(), PAUSE_AFTER_FAILURE, { immediate: false })
  /** Answers may still be from the copy. */
  let isOutdated = false

  const sync = useDebounceFn(async () => {
    if (!isConnected()) return sendWhenConnected()
    try {
      await sendAndShow()
      await refreshPhotoCopies(await refreshCopy())
    } catch (error) {
      // After signing in, this starts again.
      if (!hasCode(error, "not_signed_in") && !(await isConnectionLost(error))) later.start()
    }
  }, PAUSE)

  async function sendAndShow() {
    // If it fails, some of it may have been sent.
    let hasSent = true
    try {
      hasSent = await sendAll()
    } finally {
      if (hasSent || isOutdated) void queryClient.invalidateQueries()
      isOutdated = false
    }
  }

  watch(connected, (isBack) => {
    if (!isBack) isOutdated = true
    void sync()
  })
  useEventListener(document, "visibilitychange", () => {
    if (!document.hidden) void sync()
  })
  onScopeDispose(
    queryClient.getMutationCache().subscribe((event) => {
      if (event.type === "updated" && event.action.type === "success") void sync()
    }),
  )

  void forgetDiscardedPhotos()
  void sync()
}

async function forgetDiscardedPhotos() {
  const { notes } = await readUnsent()
  const waiting = notes.flatMap(({ fields }) => fields.photoIds)
  await forgetUnusedPhotos([...waiting, ...draftPhotos()])
}

interface BackgroundSync {
  sync?: { register: (tag: string) => Promise<void> }
}

/** Lets the browser send it even if the page is closed by then. Only those based on Chromium can. */
async function sendWhenConnected() {
  const { notes, places } = await readUnsent()
  if (notes.length + places.length === 0) return
  // Asks the browser not to delete it when the device runs out of space.
  void navigator.storage?.persist?.()
  const worker = (await navigator.serviceWorker?.getRegistration()) as BackgroundSync | undefined
  await worker?.sync?.register(SEND).catch(() => undefined)
}
