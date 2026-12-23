import { Blob as NodeBlob } from "node:buffer"

import { screen, waitFor } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { afterEach, expect, test } from "vitest"

import type { Export, Import } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, PERSONAL, server, SHED } from "@/testing/server"

import { stopUpload } from "./upload"

afterEach(stopUpload)

const readyExport = (id: string, workspace_ids: string[]): Export => ({
  id,
  workspace_ids,
  status: "ready",
  file_name: "tesseract-2026-12-23.zip",
  size: 1_250_000,
  records: 12,
  photos: 1,
  missing_photos: 0,
  expires_at: "2026-12-30T10:00:00Z",
})

const newImport = (id: string, status: Import["status"], more: Partial<Import> = {}): Import => ({
  id,
  status,
  file_name: "export.zip",
  size: 600_000,
  received: 600_000,
  contents: null,
  progress: { total: 0, added: 0, known: 0, refused_photos: 0 },
  ...more,
})

const FILE = new File([new Uint8Array(600_000)], "export.zip", { type: "application/zip" })
// Vitest can't send what this version of jsdom slices.
FILE.slice = () => new NodeBlob(["part"]) as Blob

const CONTENTS: Import["contents"] = {
  workspaces: [
    { id: "w1", name: "Old name", records: 5, photos: 2 },
    { id: "x2", name: "shed", records: 1, photos: 0 },
    { id: "x3", name: "Family", records: 3, photos: 0 },
  ],
  refused_records: 1,
  problems: [{ line: 4, reason: "the text is empty" }],
  missing_photos: 0,
}

/** Answers with what the test sets. */
function answerWith(state: { export: Export | null; import: Import | null }) {
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([PERSONAL, FAMILY, SHED])),
    http.get("/api/export", () => HttpResponse.json(state.export)),
    http.get("/api/import", () => HttpResponse.json(state.import)),
  )
}

test("prepares a file with the chosen workspaces", async () => {
  answerWith({ export: null, import: null })
  server.use(
    http.post("/api/export", async ({ request }) => {
      const { id, workspace_ids } = (await request.json()) as Export
      return HttpResponse.json(readyExport(id, workspace_ids))
    }),
  )
  const { user } = await openPage("/export-and-import")

  await user.click(await screen.findByRole("checkbox", { name: "Family" }))
  await user.click(screen.getByRole("button", { name: "Prepare the file" }))
  const link = await screen.findByRole("link", { name: "Download" })
  expect(link).toHaveAttribute("href", expect.stringMatching(/^\/api\/export\/.+\/file$/))
  expect(screen.getByText(/1\.3 MB, 12 notes and items, 1 photo\. Kept until/)).toBeVisible()
})

test("continues an interrupted upload with the same file", async () => {
  const state = { export: null, import: newImport("i1", "uploading", { received: 300_000 }) }
  answerWith(state)
  const offsets: (string | null)[] = []
  server.use(
    http.post("/api/import", async ({ request }) => {
      expect(await request.json()).toMatchObject({ id: "i1", size: 600_000 })
      return HttpResponse.json(state.import)
    }),
    http.put("/api/import/i1/content", ({ request }) => {
      offsets.push(new URL(request.url).searchParams.get("offset"))
      if (offsets.length === 1) return HttpResponse.error()
      state.import = newImport("i1", "ready", { contents: CONTENTS })
      return HttpResponse.json(state.import)
    }),
  )
  const { user } = await openPage("/export-and-import")

  expect(await screen.findByText(/export\.zip stopped at 50%/)).toBeVisible()
  await user.upload(screen.getByLabelText("Choose a file"), FILE)
  expect(await screen.findByText("The connection failed. Trying again…")).toBeVisible()
  expect(await screen.findByText("Old name", {}, { timeout: 3000 })).toBeVisible()
  expect(offsets).toEqual(["300000", "300000"])
})

test("imports into the workspaces that the person chooses", async () => {
  const state = { export: null, import: newImport("i1", "ready", { contents: CONTENTS }) }
  answerWith(state)
  let sent: unknown
  server.use(
    http.post("/api/import/i1/start", async ({ request }) => {
      sent = await request.json()
      const progress = { total: 6, added: 4, known: 2, refused_photos: 0 }
      state.import = newImport("i1", "done", { contents: CONTENTS, progress })
      return HttpResponse.json(state.import)
    }),
  )
  const { user } = await openPage("/export-and-import")

  const into = await screen.findByRole("combobox", { name: "Import Old name into" })
  expect(into).toHaveDisplayValue("Into Personal")
  expect(screen.getByRole("combobox", { name: "Import shed into" })).toHaveDisplayValue("Into Shed")
  const family = screen.getByRole("combobox", { name: "Import Family into" })
  expect(family).toHaveDisplayValue("Into a new workspace")
  expect(screen.getByText("Line 4: the text is empty")).toBeVisible()

  await user.selectOptions(into, "Don't import")
  await user.click(screen.getByRole("button", { name: "Import" }))
  expect(await screen.findByText("Imported 4 notes and items.")).toBeVisible()
  expect(sent).toEqual({
    workspaces: [
      { from_id: "x2", to_id: "w3" },
      { from_id: "x3", to_id: null },
    ],
  })
})

test("says what a stopped import has done, and tries again", async () => {
  const progress = { total: 9, added: 4, known: 0, refused_photos: 0 }
  const state = {
    export: null,
    import: newImport("i1", "stopped", { contents: CONTENTS, progress }),
  }
  answerWith(state)
  server.use(
    http.post("/api/import/i1/retry", () => {
      state.import = newImport("i1", "done", { progress: { ...progress, added: 9 } })
      return HttpResponse.json(state.import)
    }),
  )
  const { user } = await openPage("/export-and-import")

  expect(await screen.findByText(/4 notes and items of 9 were\s+imported and stay/)).toBeVisible()
  await user.click(screen.getByRole("button", { name: "Try again" }))
  await waitFor(() => expect(screen.getByText("Imported 9 notes and items.")).toBeVisible())
})
