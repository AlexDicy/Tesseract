import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { server } from "@/testing/server"

import { api, deleted } from "./client"

test.each([
  ["what Tesseract says", HttpResponse.json({ code: "invalid" }, { status: 400 }), "invalid"],
  [
    "a proxy without Tesseract",
    new HttpResponse("<h1>Bad gateway", { status: 502 }),
    "unavailable",
  ],
  ["no connection", HttpResponse.error(), "unreachable"],
])("recognizes %s", async (_, answer, code) => {
  server.use(http.get("/api/me", () => answer))
  await expect(api.GET("/api/me")).rejects.toMatchObject({ code })
})

test("a repeated deletion succeeds", async () => {
  server.use(
    http.delete("/api/sessions/1", () => HttpResponse.json({ code: "not_found" }, { status: 404 })),
  )
  const request = api.DELETE("/api/sessions/{session_id}", {
    params: { path: { session_id: "1" } },
  })
  await expect(deleted(request)).resolves.toBeUndefined()
})
