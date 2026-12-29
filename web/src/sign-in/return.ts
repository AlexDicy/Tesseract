import type { Router } from "vue-router"

import { forgetCopies } from "@/offline/forget"

/** In the session storage, because signing in may lead over the website of a provider. */
const KEY = "page-after-sign-in"

/** The pages that people reach from outside, through an app, a shortcut, by sharing or a label. */
const FROM_OUTSIDE = /^\/(authorize$|shared\/|places\/|notes\/new$|items\/new$)/

export function askToSignIn(router: Router) {
  // The session may have been ended because the device was lost.
  void forgetCopies()
  const { path, fullPath } = router.currentRoute.value
  if (FROM_OUTSIDE.test(path)) sessionStorage.setItem(KEY, fullPath)
  return router.replace("/sign-in")
}

export function takePageAfterSignIn() {
  const page = sessionStorage.getItem(KEY)
  sessionStorage.removeItem(KEY)
  return page
}
