import type { Router } from "vue-router"

/** In the session storage, because signing in may lead over the website of a provider. */
const KEY = "page-after-sign-in"

/** An app that waits for an answer gets it after the person has signed in. */
export function askToSignIn(router: Router) {
  const { path, fullPath } = router.currentRoute.value
  if (path === "/authorize") sessionStorage.setItem(KEY, fullPath)
  return router.replace("/sign-in")
}

export function takePageAfterSignIn() {
  const page = sessionStorage.getItem(KEY)
  sessionStorage.removeItem(KEY)
  return page
}
