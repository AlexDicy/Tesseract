import { VueQueryPlugin } from "@tanstack/vue-query"
import userEvent from "@testing-library/user-event"
import { render } from "@testing-library/vue"
import { createMemoryHistory } from "vue-router"

import App from "@/App.vue"
import { createQueryClient } from "@/query-client"
import { createAppRouter } from "@/router"
import { askToSignIn } from "@/sign-in/return"

/** Opens the whole app at an address. Only the server's answers are replaced. */
export async function openPage(path: string) {
  const router = createAppRouter(createMemoryHistory())
  const queryClient = createQueryClient({
    onSignedOut: () => void askToSignIn(router),
    retryDelay: () => 0,
  })
  await router.push(path)
  render(App, { global: { plugins: [router, [VueQueryPlugin, { queryClient }]] } })
  return { user: userEvent.setup(), path: () => router.currentRoute.value.fullPath }
}
