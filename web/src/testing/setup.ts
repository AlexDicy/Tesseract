import "@testing-library/jest-dom/vitest"

import { cleanup } from "@testing-library/vue"
import { afterAll, afterEach, beforeAll } from "vitest"

import { forgetDrafts } from "@/notes/drafts"

import { server } from "./server"

// jsdom does not open dialogs yet.
HTMLDialogElement.prototype.showModal = function () {
  this.open = true
}
HTMLDialogElement.prototype.close = function () {
  this.open = false
}

beforeAll(() => server.listen({ onUnhandledFrame: "error" }))
afterEach(() => {
  cleanup()
  server.resetHandlers()
  forgetDrafts()
  localStorage.clear()
  sessionStorage.clear()
})
afterAll(() => server.close())
