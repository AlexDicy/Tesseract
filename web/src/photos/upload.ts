import { api, dataOf } from "@/api/client"
import { LocalError } from "@/api/errors"

export const PHOTO_TYPES = ["image/jpeg", "image/png", "image/webp"]
export const MAX_PHOTOS = 10
/** The server's limit, in megabytes. */
const MAX_SIZE = 40
/** Small, so that a lost connection costs little, and many proxies allow no more than 1 MB. */
const PART_SIZE = 512 * 1024

interface Upload {
  workspaceId: string
  /** With the same id, an interrupted upload continues where it stopped. */
  id: string
  file: File
  signal: AbortSignal
  onProgress: (share: number) => void
}

/** Returns the id of the known place where the photo was taken. */
export async function uploadPhoto({ workspaceId, id, file, signal, onProgress }: Upload) {
  if (!PHOTO_TYPES.includes(file.type))
    throw new LocalError("Only JPEG, PNG and WebP photos work here.")
  if (file.size > MAX_SIZE * 1024 * 1024)
    throw new LocalError(`This photo is larger than ${MAX_SIZE} MB.`)

  const path = { workspace_id: workspaceId, photo_id: id }
  let { received } = await dataOf(
    api.POST("/api/workspaces/{workspace_id}/photos", { params: { path }, body: { id }, signal }),
  )
  while (received < file.size) {
    onProgress(received / file.size)
    const part = file.slice(received, received + PART_SIZE)
    ;({ received } = await dataOf(
      api.PUT("/api/workspaces/{workspace_id}/photos/{photo_id}/content", {
        params: { path, query: { offset: received } },
        // The description of the API has no better type for bytes.
        body: part as never,
        bodySerializer: () => part,
        headers: { "Content-Type": "application/octet-stream" },
        signal,
      }),
    ))
  }
  onProgress(1)
  const { place_id } = await dataOf(
    api.POST("/api/workspaces/{workspace_id}/photos/{photo_id}/finish", {
      params: { path },
      body: { sha256: await checksumOf(file) },
      signal,
    }),
  )
  return place_id ?? undefined
}

export const photoAddress = (workspaceId: string, id: string, size: "small" | "large") =>
  `/api/workspaces/${workspaceId}/photos/${id}?size=${size}`

/** SHA-256, in base64url without padding. */
async function checksumOf(file: File): Promise<string> {
  const hash = await crypto.subtle.digest("SHA-256", await file.arrayBuffer())
  const base64 = btoa(String.fromCharCode(...new Uint8Array(hash)))
  return base64.replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")
}
