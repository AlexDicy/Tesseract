import { useEventListener } from "@vueuse/core"
import { shallowRef } from "vue"

/** Only in browsers based on Chromium, so TypeScript doesn't know it. */
interface InstallPromptEvent extends Event {
  prompt(): Promise<{ outcome: "accepted" | "dismissed" }>
}

const offer = shallowRef<InstallPromptEvent>()

/** The browser offers it once, soon after the page has opened. */
export function awaitInstallOffer() {
  useEventListener(window, "beforeinstallprompt", (event) => {
    event.preventDefault()
    offer.value = event as InstallPromptEvent
  })
  useEventListener(window, "appinstalled", () => (offer.value = undefined))
}

export function useInstallOffer() {
  async function install() {
    await offer.value?.prompt()
    // It works only once. The browser makes a new offer if the person declined.
    offer.value = undefined
  }
  return { offer, install }
}

/** iPhones and iPads make no offer. There, only Apple's browsers have this property. */
export const isAppleTouchBrowser = () => "standalone" in navigator && navigator.maxTouchPoints > 1
export const isInstalled = () => matchMedia("(display-mode: standalone)").matches
