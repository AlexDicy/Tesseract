import type { Router } from "vue-router"

/** In the session storage, because signing in may lead over the website of a provider. */
const KEY = "page-after-sign-in"

/** An app that waits for an answer, and what someone shared, are still there after signing in. */
export function askToSignIn(router: Router) {
  const { path, fullPath } = router.currentRoute.value
  if (path === "/authorize" || path.startsWith("/shared/")) sessionStorage.setItem(KEY, fullPath)
  return router.replace("/sign-in")
}

export function takePageAfterSignIn() {
  const page = sessionStorage.getItem(KEY)
  sessionStorage.removeItem(KEY)
  return page
}
