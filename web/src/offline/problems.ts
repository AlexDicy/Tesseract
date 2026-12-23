import { ApiError, describeError } from "@/api/errors"

import type { UnsentNote } from "./unsent"

export const describeProblem = (problem: NonNullable<UnsentNote["problem"]>) =>
  problem === "changed"
    ? "This was changed somewhere else too."
    : describeError(new ApiError(problem))
