import { whenever } from "@vueuse/core"
import { type Ref, ref } from "vue"

import { locate } from "./location"
import { placeAt, usePlaces } from "./queries"

/**
 * The place where the person is, unless something better is set first. Only asks for the location
 * when there are places that can be recognized by it.
 */
export function useSuggestedPlace(workspaceId: string): Ref<string | undefined> {
  const suggested = ref<string>()
  const { data: places } = usePlaces(workspaceId)
  whenever(
    () => places.value?.some((place) => place.has_location),
    async () => {
      try {
        const here = await placeAt(workspaceId, await locate())
        suggested.value ??= here
      } catch {
        // Then people choose the place themselves.
      }
    },
    { immediate: true, once: true },
  )
  return suggested
}
