import { useMutation, useQueryClient } from "@tanstack/vue-query"
import { useRouter } from "vue-router"

import { api } from "@/api/client"
import { forgetDrafts } from "@/notes/drafts"
import { forgetCopies } from "@/offline/forget"
import { forgetUnsent } from "@/offline/unsent"
import { forgetPhotos } from "@/offline/unsent-photos"
import { forgetRecentPlaces } from "@/places/recent"
import { clearShared } from "@/sharing/inbox"

/** Opens the start page for the person who just signed in. */
export function useEnter() {
  const router = useRouter()
  const queryClient = useQueryClient()
  return async () => {
    // Someone else may have been signed in before.
    queryClient.clear()
    await router.replace("/")
  }
}

export function useSignOut() {
  const router = useRouter()
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => api.POST("/api/sign-out"),
    async onSuccess() {
      forgetDrafts()
      forgetRecentPlaces()
      await Promise.all([clearShared(), forgetUnsent(), forgetPhotos(), forgetCopies()])
      await router.replace("/sign-in")
      queryClient.clear()
    },
  })
}
