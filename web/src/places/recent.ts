import { useLocalStorage } from "@vueuse/core"
import { computed } from "vue"

const MAX = 3

/** The ids of the places that were chosen last on this device, by workspace. */
const recent = useLocalStorage<Record<string, string[]>>("recent-places", {})

export const useRecentPlaces = (workspaceId: string) =>
  computed(() => recent.value[workspaceId] ?? [])

export function rememberPlace(workspaceId: string, id: string) {
  const others = (recent.value[workspaceId] ?? []).filter((other) => other !== id)
  recent.value[workspaceId] = [id, ...others].slice(0, MAX)
}

export function forgetRecentPlaces() {
  recent.value = {}
}
