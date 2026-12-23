import { parse } from "uuid"

import { api, dataOf } from "@/api/client"

/** Lets the person pick one of the passkeys that the browser knows. */
export async function signInWithPasskey() {
  refuseOldBrowsers()
  const { attempt, options } = await dataOf(api.POST("/api/sign-in/passkey/options"))
  const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(
    options as unknown as PublicKeyCredentialRequestOptionsJSON,
  )
  const credential = await navigator.credentials.get({ publicKey })
  return dataOf(api.POST("/api/sign-in/passkey", { body: { attempt, ...toJson(credential) } }))
}

/** An invitation adds the passkey to the invited person instead, and signs them in. */
export async function addPasskey(name: string, invitation?: string) {
  refuseOldBrowsers()
  const { attempt, options } = await dataOf(
    api.POST("/api/sign-ins/passkey/options", { body: { invitation } }),
  )
  const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(
    options as unknown as PublicKeyCredentialCreationOptionsJSON,
  )
  const credential = await navigator.credentials.create({ publicKey })
  return dataOf(
    api.POST("/api/sign-ins/passkey", { body: { attempt, name, ...toJson(credential) } }),
  )
}

/** TypeScript does not know it yet. */
interface PasskeySignals {
  signalCurrentUserDetails?: (details: {
    rpId: string
    userId: string
    name: string
    displayName: string
  }) => Promise<void>
}

/** Shows a person's new name on the passkeys of this device, if the browser can do that. */
export async function renamePasskeys({ id, name }: { id: string; name: string }) {
  if (!("PublicKeyCredential" in window)) return
  const userId = btoa(String.fromCharCode(...parse(id)))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "")
  const details = { rpId: location.hostname, userId, name, displayName: name }
  const passkeys = PublicKeyCredential as PasskeySignals
  await passkeys.signalCurrentUserDetails?.(details).catch(() => undefined)
}

function toJson(credential: Credential | null) {
  return { credential: (credential as PublicKeyCredential).toJSON() as Record<string, never> }
}

function refuseOldBrowsers() {
  if (!("PublicKeyCredential" in window && "parseRequestOptionsFromJSON" in PublicKeyCredential)) {
    throw new DOMException("no passkeys", "NotSupportedError")
  }
}
