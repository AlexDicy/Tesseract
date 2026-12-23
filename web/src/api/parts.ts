/** Small, so that a lost connection costs little, and many proxies allow no more than 1 MB. */
const PART_SIZE = 512 * 1024

/** What a request needs to upload the part of a file that starts there. */
export function partOf(file: File, start: number) {
  const part = file.slice(start, start + PART_SIZE)
  return {
    // The description of the API has no better type for bytes.
    body: part as never,
    bodySerializer: () => part,
    headers: { "Content-Type": "application/octet-stream" },
  }
}
