import type { Note } from "@/api/types"
import { photoAddress } from "@/photos/upload"

/** The service worker answers from here. */
export const PHOTO_CACHE = "photos"

/** Browsers have no cache on pages without HTTPS. */
const isSupported = () => "caches" in globalThis

/** Keeps a small copy of each photo. If the connection is lost, the next time continues. */
export async function refreshPhotoCopies(notes: Note[]) {
  if (!isSupported()) return
  await navigator.locks.request(PHOTO_CACHE, { ifAvailable: true }, async (lock) => {
    if (!lock) return
    const cache = await caches.open(PHOTO_CACHE)
    const wanted = new Set(
      notes.flatMap(({ workspace_id, photo_ids }) =>
        photo_ids.map(
          (id) => new URL(photoAddress(workspace_id, id, "small"), location.origin).href,
        ),
      ),
    )
    for (const { url } of await cache.keys()) {
      if (!wanted.delete(url)) await cache.delete(url)
    }
    for (const url of wanted) {
      const answer = await fetch(url)
      if (answer.ok) await cache.put(url, answer)
    }
  })
}

export async function forgetPhotoCopies() {
  if (isSupported()) await caches.delete(PHOTO_CACHE)
}
