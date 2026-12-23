import { forgetCopy } from "./copy"
import { forgetPhotoCopies } from "./photo-copies"

/** Deletes what this device can download again. */
export const forgetCopies = () => Promise.all([forgetCopy(), forgetPhotoCopies()])
