import { shallowReactive, shallowRef } from "vue"

import { api, dataOf } from "@/api/client"
import { isTemporary } from "@/api/errors"
import { partOf } from "@/api/parts"

const MAX_PAUSE = 15_000

interface Upload {
  id: string
  file: File
  /** Between 0 and 1. */
  progress: number
  /** Whether the connection is lost at the moment. */
  isWaiting: boolean
  error?: unknown
}

/** Outside of the page, because it goes on while the person looks at another one. */
export const upload = shallowRef<Upload>()
let aborter = new AbortController()

/** With the id of an interrupted upload, continues it. Repeats what fails until it has arrived. */
export async function startUpload(id: string, file: File, onReceived: () => Promise<void>) {
  stopUpload()
  aborter = new AbortController()
  const { signal } = aborter
  const current: Upload = shallowReactive({ id, file, progress: 0, isWaiting: false })
  upload.value = current

  const patiently = async <T>(request: () => Promise<T>): Promise<T> => {
    for (let pause = 1000; ; pause = Math.min(pause * 2, MAX_PAUSE)) {
      try {
        const answer = await request()
        current.isWaiting = false
        return answer
      } catch (error) {
        if (signal.aborted || !isTemporary(error)) throw error
        current.isWaiting = true
        await new Promise((resolve) => setTimeout(resolve, pause))
      }
    }
  }

  try {
    const body = { id, file_name: file.name, size: file.size }
    let { received } = await patiently(() => dataOf(api.POST("/api/import", { body, signal })))
    while (received < file.size) {
      current.progress = received / file.size
      const query = { offset: received }
      ;({ received } = await patiently(() =>
        dataOf(
          api.PUT("/api/import/{import_id}/content", {
            params: { path: { import_id: id }, query },
            ...partOf(file, received),
            signal,
          }),
        ),
      ))
    }
    await onReceived()
    if (upload.value?.id === id) upload.value = undefined
  } catch (error) {
    if (!signal.aborted) current.error = error
  }
}

export function stopUpload() {
  aborter.abort()
  upload.value = undefined
}
