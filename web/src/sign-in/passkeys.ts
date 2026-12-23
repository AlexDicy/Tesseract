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

function toJson(credential: Credential | null) {
  return { credential: (credential as PublicKeyCredential).toJSON() as Record<string, never> }
}

function refuseOldBrowsers() {
  if (!("PublicKeyCredential" in window && "parseRequestOptionsFromJSON" in PublicKeyCredential)) {
    throw new DOMException("no passkeys", "NotSupportedError")
  }
}
