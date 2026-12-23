import { screen, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test, vi } from "vitest"

import type { Place } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { server } from "@/testing/server"

const place = (id: string, parent_id: string | null): Place => ({
  id,
  name: `The ${id}`,
  parent_id,
  has_location: false,
})
const PLACES = [place("house", null), place("cellar", "house"), place("box", "cellar")]

test("prints labels that open the chosen places, after the used ones on the sheet", async () => {
  server.use(http.get("/api/workspaces/:workspace/places", () => HttpResponse.json(PLACES)))
  const print = vi.spyOn(window, "print").mockReturnValue()
  const { user } = await openPage("/workspaces/w1/labels?place=cellar")
  expect(await screen.findByLabelText("The cellar")).toBeChecked()
  expect(screen.queryByLabelText("The house")).not.toBeInTheDocument()
  await user.click(screen.getByLabelText("The box"))
  await user.click(screen.getByLabelText("Also print where the place is"))
  await user.selectOptions(screen.getByLabelText("Paper"), "A4, 8 labels of 99.1 × 67.7 mm")
  const used = screen.getByLabelText("Labels already used on the first sheet")
  await user.type(used, "7")
  await user.click(screen.getByRole("button", { name: "Print 2 labels" }))
  expect(print).toHaveBeenCalledOnce()

  const [first, second] = document.querySelectorAll<HTMLElement>(".label-sheets > *")
  expect(first!.children).toHaveLength(8)
  expect(first).toHaveTextContent("The cellarThe house")
  expect(second).toHaveTextContent("The boxThe house › The cellar")
  const address = `${location.origin}/places/box`
  expect(within(second!).getByLabelText(address)).toBeInTheDocument()
})
