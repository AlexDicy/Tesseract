import { screen, within } from "@testing-library/vue"
import { http, HttpResponse } from "msw"
import { expect, test } from "vitest"

import type { Member } from "@/api/types"
import { openPage } from "@/testing/open-page"
import { FAMILY, failure, server } from "@/testing/server"

test("shares a workspace", async () => {
  const members: Member[] = [{ user_id: "u1", user_name: "ada", role: "owner" }]
  server.use(
    http.get("/api/workspaces/w1/members", () => HttpResponse.json(members)),
    http.post("/api/workspaces/w1/members", async ({ request }) => {
      const member = (await request.json()) as Omit<Member, "user_id">
      if (member.user_name === "nobody") return failure("not_found", 404)
      members.push({ user_id: "u2", ...member })
      return new HttpResponse(null, { status: 204 })
    }),
  )
  const { user } = await openPage("/workspaces/w1")

  const name = await screen.findByLabelText("User name")
  await user.type(name, "nobody")
  await user.click(screen.getByRole("button", { name: "Share" }))
  expect(await screen.findByRole("alert")).toHaveTextContent("Nobody here has this name.")

  await user.clear(name)
  await user.type(name, "ben")
  await user.selectOptions(screen.getByLabelText("Role"), "Can look")
  await user.click(screen.getByRole("button", { name: "Share" }))

  const ben = (await screen.findByText("ben")).closest("li")!
  expect(ben).toHaveTextContent("Can look")
  expect(within(ben).getByRole("button", { name: "Remove" })).toBeVisible()
  const ada = screen.getByText("ada").closest("li")!
  expect(within(ada).queryByRole("button")).not.toBeInTheDocument()
})

test("only owners can share and remove", async () => {
  server.use(
    http.get("/api/workspaces", () => HttpResponse.json([FAMILY])),
    http.get("/api/workspaces/w2/members", () =>
      HttpResponse.json([
        { user_id: "u1", user_name: "ada", role: "owner" },
        { user_id: "u2", user_name: "ben", role: "reader" },
      ]),
    ),
  )
  await openPage("/workspaces/w2")
  expect(await screen.findByText("ben")).toBeVisible()
  expect(screen.queryByRole("button", { name: /Share|Remove/ })).not.toBeInTheDocument()
})
