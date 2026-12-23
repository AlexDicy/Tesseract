import type { QueryClient } from "@tanstack/vue-query"
import type { Router } from "vue-router"

/** The service worker opens the page without a connection, and receives what is shared. */
export async function startServiceWorker(router: Router, queryClient: QueryClient) {
  if (!import.meta.env.PROD || !("serviceWorker" in navigator)) return
  const { serviceWorker } = navigator

  // An installed app can stay open for weeks, so it changes to a new version while it is used:
  // between two pages, where nothing gets lost.
  let hasNewWorker = false
  serviceWorker.addEventListener("controllerchange", () => (hasNewWorker = true))
  router.afterEach(async () => {
    if (!hasNewWorker || queryClient.isMutating() > 0) return
    // The new worker has stored only its own version of the page.
    if (!(await caches.match(import.meta.url))) location.reload()
  })

  // Browsers may refuse it, such as in a private window. Everything else works without it.
  const registration = await serviceWorker.register("/service-worker.js").catch(() => undefined)
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) registration?.update().catch(() => undefined)
  })
}
