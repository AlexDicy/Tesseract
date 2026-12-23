import { expect, type Page } from "@playwright/test"

/** Until this device has what it needs to work without a connection. */
export const waitForCopy = (page: Page, notes = 0) =>
  expect.poll(() => page.evaluate(countCopiedNotes)).toBe(notes)

/** Runs in the page. */
async function countCopiedNotes() {
  await navigator.serviceWorker.ready
  const isKnown = (await indexedDB.databases()).some(({ name }) => name === "copy")
  if (!isKnown) return -1
  return new Promise<number>((resolve, reject) => {
    const opening = indexedDB.open("copy")
    opening.onerror = () => reject(new Error("no database"))
    opening.onsuccess = () => {
      const database = opening.result
      const reading = database.transaction("copy").objectStore("copy").get("copy")
      reading.onsuccess = () => {
        database.close()
        resolve((reading.result as { notes: unknown[] } | undefined)?.notes.length ?? -1)
      }
    }
  })
}
