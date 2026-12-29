import { useEventListener, useTimeoutFn } from "@vueuse/core"
import { computed, onBeforeUnmount, ref } from "vue"

import type { Note, Stock } from "@/api/types"

import { useUpdateStock } from "./queries"

/** Several taps are saved as one change, which also makes one earlier version. */
const PAUSE = 800

/** The counts of an item, which save themselves once the person stops changing them. */
export function useCounting(note: () => Note) {
  const update = useUpdateStock(note())
  const changed = ref<Stock[]>()
  const { start, stop, isPending } = useTimeoutFn(save, PAUSE, { immediate: false })

  function save() {
    stop()
    if (!changed.value) return
    update.mutate(changed.value, {
      onSettled() {
        if (!isPending.value) changed.value = undefined
      },
    })
  }

  const saveNow = () => isPending.value && save()
  onBeforeUnmount(saveNow)
  // A phone may close the page without another chance.
  useEventListener(document, "visibilitychange", () => document.hidden && saveNow())

  const stock = computed({
    get: () => changed.value ?? note().stock,
    set(stock) {
      changed.value = stock
      start()
    },
  })
  return { stock, update }
}
