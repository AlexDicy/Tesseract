import { LocalError } from "@/api/errors"

export interface Location {
  latitude: number
  longitude: number
}

/** In metres. A computer without GPS may only know the city. */
const MAX_ERROR = 1000

/** Where this device is. The browser asks the person for permission. */
export function locate(): Promise<Location> {
  return new Promise((resolve, reject) => {
    const fail = (reason: string) =>
      reject(new LocalError(`${reason} You can still choose the place yourself.`))
    // Browsers have this only on secure pages.
    if (!("geolocation" in navigator)) return fail("This browser can't tell where you are.")
    navigator.geolocation.getCurrentPosition(
      ({ coords: { latitude, longitude, accuracy } }) =>
        accuracy > MAX_ERROR
          ? fail("This device doesn't know precisely enough where you are.")
          : resolve({ latitude, longitude }),
      ({ code, PERMISSION_DENIED }) =>
        fail(
          code === PERMISSION_DENIED
            ? "Your browser doesn't share your location with this page."
            : "Your location isn't available right now.",
        ),
      { timeout: 15_000, maximumAge: 5 * 60_000 },
    )
  })
}
