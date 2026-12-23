import type { components } from "./schema"

type ErrorBody = components["schemas"]["Error"]
export type ErrorCode = ErrorBody["code"] | "unreachable"

export class ApiError extends Error {
  constructor(
    readonly code: ErrorCode,
    message: string = code,
  ) {
    super(message)
  }
}

/** Something that the browser refused. The message is for the person. */
export class LocalError extends Error {}

export async function errorOf(response: Response): Promise<ApiError> {
  const body = (await response.json().catch(() => null)) as Partial<ErrorBody> | null
  if (body?.code) return new ApiError(body.code, body.message)
  // Not from Tesseract, but from a proxy in front of it.
  return new ApiError([502, 503, 504].includes(response.status) ? "unavailable" : "internal")
}

export function hasCode(error: unknown, code: ErrorCode): boolean {
  return error instanceof ApiError && error.code === code
}

/** Whether the same request may work a moment later. */
export function isTemporary(error: unknown): boolean {
  return hasCode(error, "unreachable") || hasCode(error, "unavailable")
}

const DESCRIPTIONS: Record<ErrorCode, string> = {
  invalid: "Something in this isn't valid. Check it and try again.",
  contains_secret:
    "This looks like it contains a password, key or recovery phrase. Write down where the secret is kept instead.",
  not_signed_in: "You've been signed out. Sign in again.",
  passkey_refused: "This passkey isn't known here. Try another one.",
  attempt_expired: "That took too long. Try again.",
  not_allowed: "You aren't allowed to do this.",
  not_found: "This doesn't exist any more.",
  already_exists: "This is already in use.",
  place_not_empty: "There are still things in this place, or other places. Move them first.",
  unsupported_photo: "This photo can't be read. Use a JPEG, PNG or WebP file.",
  unavailable: "Tesseract can't answer right now. Try again in a moment.",
  unreachable: "Can't reach Tesseract. Check your connection and try again.",
  internal: "Something went wrong in Tesseract. Try again later.",
}

export const describeNameError = (error: unknown) =>
  hasCode(error, "already_exists") ? "Someone here already has this name." : describeError(error)

/** What browsers throw when they are asked for a passkey. */
const PASSKEY_DESCRIPTIONS: Record<string, string> = {
  NotAllowedError: "Cancelled, or it took too long. Try again when you're ready.",
  InvalidStateError: "This device already has a passkey for your account.",
  NotSupportedError: "This browser doesn't support passkeys.",
}

export function describeError(error: unknown): string {
  if (error instanceof ApiError) return DESCRIPTIONS[error.code]
  if (error instanceof LocalError) return error.message
  const description = error instanceof DOMException && PASSKEY_DESCRIPTIONS[error.name]
  return description || "Something went wrong. Try again."
}
