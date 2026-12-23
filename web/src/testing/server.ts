import { http, HttpResponse } from "msw"
import { setupServer } from "msw/node"

import type { Note, Workspace } from "@/api/types"

export const PERSONAL: Workspace = { id: "w1", name: "Personal", role: "owner" }
export const FAMILY: Workspace = { id: "w2", name: "Family", role: "reader" }

/** What the tests don't change. */
export const server = setupServer(
  http.get("/api/sign-in", () => HttpResponse.json({ provider: null })),
  http.get("/api/workspaces", () => HttpResponse.json([PERSONAL])),
  http.get("/api/workspaces/:workspace/places", () => HttpResponse.json([])),
  http.get("/api/workspaces/:workspace/records", () => HttpResponse.json({ records: [] })),
)

export function note(id: string, text: string, context: string | null = null): Note {
  const time = "2026-12-22T10:00:00Z"
  return { id, text, context, stock: [], photo_ids: [], created_at: time, updated_at: time }
}

export function failure(code: string, status: number) {
  return HttpResponse.json({ code, message: code }, { status })
}
