import "@testing-library/jest-dom/vitest"
import "fake-indexeddb/auto"

import { cleanup } from "@testing-library/vue"
import { afterAll, afterEach, beforeAll } from "vitest"

import { forgetDrafts } from "@/notes/drafts"
import { clearShared } from "@/sharing/inbox"

import { server } from "./server"

// jsdom does not open dialogs yet.
HTMLDialogElement.prototype.showModal = function () {
  this.open = true
}
HTMLDialogElement.prototype.close = function () {
  this.open = false
}

// Nor does it show files.
URL.createObjectURL = () => "blob:preview"
URL.revokeObjectURL = () => undefined
window.scrollTo = () => undefined

beforeAll(() => server.listen({ onUnhandledFrame: "error" }))
afterEach(async () => {
  cleanup()
  server.resetHandlers()
  forgetDrafts()
  await clearShared()
  localStorage.clear()
  sessionStorage.clear()
})
afterAll(() => server.close())
