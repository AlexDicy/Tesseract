import { expect, test } from "vitest"

import { note } from "@/testing/server"

import { search } from "./answers"
import type { Copy } from "./copy"

const PLACES = [
  { id: "house", name: "Casa", parent_id: null, has_location: false },
  { id: "cellar", name: "Cantina", parent_id: "house", has_location: false },
]
const COPY: Copy = {
  workspaces: [],
  places: { w1: PLACES },
  notes: [
    {
      ...note("1", "Claw hammer", "Breaks hard things"),
      stock: [{ count: 1, place_id: "cellar" }],
    },
    note("2", "Where the spare keys are: with the neighbour"),
    note("3", "Caffè in grani, scaffale in alto"),
    note("4", "Boiler, serial number 4711"),
    note("5", "Schlagbohrmaschine"),
  ],
  updatedAt: "2026-12-23T10:00:00Z",
}

test.each([
  ["where is the hammer?", ["1"]],
  ["hammre", ["1"]],
  ["neighb", ["2"]],
  ["caffe", ["3"]],
  ["scaffali", ["3"]],
  ["what is in the cantina", ["1"]],
  ["bohrmaschine", ["5"]],
  ["4711", ["4"]],
  ["4712", []],
  ["bicycle", []],
])("finds %j", (question, ids) => {
  expect(search(COPY, question).records.map(({ id }) => id)).toEqual(ids)
})
