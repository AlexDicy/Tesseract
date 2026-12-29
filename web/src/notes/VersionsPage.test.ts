import { cleanup, screen, waitFor, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import { openPage } from "@/testing/open-page"
import { note, server } from "@/testing/server"

const PAGE = "/workspaces/w1/notes/1"
const RECORD = "/api/workspaces/w1/records/1"
const jam = { ...note("1", "Jam"), stock: [{ count: 1, place_id: "shelf" }] }
const VERSION = {
  id: "v1",
  text: "Plum jam",
  context: "Sweet",
  stock: [{ count: 3, place: ["House", "Cellar"] }],
  saved_at: "2026-12-20T10:00:00Z",
}

test("restores an earlier version once the changes are saved or discarded", async () => {
  let restored = false
  server.use(
    http.get(RECORD, () => HttpResponse.json(jam)),
    http.get("/api/workspaces/w1/places", () =>
      HttpResponse.json([{ id: "shelf", name: "Shelf", parent_id: null, has_location: false }]),
    ),
    http.get(`${RECORD}/versions`, () => HttpResponse.json([VERSION])),
    http.post(`${RECORD}/versions/v1/restore`, () => {
      restored = true
      return HttpResponse.json({ ...jam, text: VERSION.text })
    }),
  )
  const openVersions = async ({ user }: Awaited<ReturnType<typeof openPage>>) => {
    await user.click(await screen.findByRole("button", { name: "More actions" }))
    await user.click(screen.getByRole("button", { name: "Earlier versions" }))
    return await screen.findAllByRole("listitem")
  }

  const editor = await openPage(`${PAGE}/edit`)
  await editor.user.type(await screen.findByLabelText("Name"), "!")
  cleanup()

  await openVersions(await openPage(PAGE))
  expect(screen.getByText("Save or discard your changes first.")).toBeVisible()
  expect(screen.queryByRole("button", { name: /Restore/ })).not.toBeInTheDocument()
  cleanup()

  const page = await openPage(PAGE)
  await page.user.click(await screen.findByRole("button", { name: "Discard changes" }))
  const [now, earlier] = await openVersions(page)
  expect(await within(now!).findByText("1 in Shelf")).toBeVisible()
  expect(within(earlier!).getByText("3 in House › Cellar")).toBeVisible()
  await page.user.click(within(earlier!).getByRole("button", { name: "Restore this version" }))
  await waitFor(() => expect(restored).toBe(true))
  expect(await screen.findByRole("searchbox")).toBeVisible()
})
