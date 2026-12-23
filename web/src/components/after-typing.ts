import { refDebounced } from "@vueuse/core"
import { computed } from "vue"

const PAUSE = 300

/** Follows a text without the spaces around it, once the person stops typing for a moment. */
export const afterTyping = (text: () => string) =>
  refDebounced(
    computed(() => text().trim()),
    PAUSE,
  )
