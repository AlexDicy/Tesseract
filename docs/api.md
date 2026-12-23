# API

How to use the REST API, for the web page and other programs. [openapi.json](openapi.json) lists every endpoint with its fields. It is generated from the code, and a test fails when it is outdated.

## Basics

- Requests and answers are JSON. Times look like `2026-12-22T21:55:00Z`.
- The session is a cookie that scripts cannot read. The web page and the API share one address, so the browser sends it by itself. Requests that come from other websites are refused.
- An error has a code for programs and a message for developers: `{"code": "not_found", "message": "record not found"}`.

| Code | Status | What to do |
|---|---|---|
| `invalid` | 400 | Correct the input. The message says what is wrong |
| `contains_secret` | 422 | Ask the person to write down where the secret is kept instead |
| `not_signed_in` | 401 | Open the sign-in page |
| `attempt_expired` | 400 | Start signing in again |
| `passkey_refused` | 403 | Offer to try another passkey |
| `not_allowed` | 403 | The person's role in the workspace does not allow this |
| `not_found` | 404 | It does not exist, or this person may not know that it does |
| `already_exists` | 409 | The id or account belongs to something else |
| `unavailable` | 503 | Try again shortly |
| `internal` | 500 | A fault in Tesseract. The cause is in its log |

**Saving can be repeated.** The caller chooses the id of a new record or workspace, a UUID of version 7. If the answer to a save gets lost, send it again with the same id: you get the record that is already there. A repeated deletion answers `not_found`, which means that it worked. No request takes longer than 45 seconds, and most take well under one. Only a very long note takes several.

## Addresses that the server opens

The server sends people to these addresses of the web page:

| Address | When | Added to the address |
|---|---|---|
| `/` | After signing in with a provider | |
| `/sign-in` | Signing in with a provider failed | `?error=` |
| `/welcome#<token>` | Someone opens their invitation link | |
| `/welcome` | Linking a provider account with an invitation failed | `?error=` |
| `/settings` | Linking a provider account worked or failed | `?error=` if it failed |

The error is `cancelled`, `attempt_expired`, `not_linked` (nobody here uses this account), `already_linked`, `invitation_expired` or `failed`. The token of an invitation is in the part of the link that browsers do not send. Keep it in `sessionStorage`, because it is needed again when linking an account fails.

## Signing in

`GET /api/me` says who is signed in, and answers `not_signed_in` if nobody is.

**With a passkey.** Nobody has to type a name: the browser shows the passkeys it has.

```js
const { attempt, options } = await post("/api/sign-in/passkey/options")
const publicKey = PublicKeyCredential.parseRequestOptionsFromJSON(options)
const credential = await navigator.credentials.get({ publicKey })
const user = await post("/api/sign-in/passkey", { attempt, credential: credential.toJSON() })
```

An attempt works once and for 5 minutes. A page that starts one when it opens, to suggest passkeys in a text field, must start a new one after that.

**With a provider.** `GET /api/sign-in` gives the provider's name, or null if none is set up. `POST /api/sign-in/provider` returns the `url` to send the browser to. The person comes back signed in, or to `/sign-in?error=`.

## Adding a way to sign in

The same requests serve new users with an invitation and people who are signed in. Only the first request differs: new users pass `{ "invitation": token }`, others pass `{}`. `POST /api/invitation` says who an invitation is for.

```js
const { attempt, options } = await post("/api/sign-ins/passkey/options", { invitation })
const publicKey = PublicKeyCredential.parseCreationOptionsFromJSON(options)
const credential = await navigator.credentials.create({ publicKey })
await post("/api/sign-ins/passkey", { attempt, credential: credential.toJSON(), name: "Phone" })
```

`POST /api/sign-ins/provider` returns the `url` for linking an account. With an invitation, both ways also sign in, and the invitation is used up.

Removing a way to sign in also ends the sessions that were started with it. The last one cannot be removed.

## Records

Everything belongs to a workspace. `GET /api/workspaces` lists the person's workspaces with their role in each: a `reader` can look, an `editor` can also change records, and an `owner` can also share the workspace.

```js
const workspace = `/api/workspaces/${id}`
await post(`${workspace}/records`, { id: uuidv7(), text: "The ladder is in the garage" })
const { records } = await post(`${workspace}/search`, { question: "How do I reach the attic?" })
```

- **Searching** returns the best record first. There is always a best one, even if nothing answers the question, so show results as suggestions.
- **Listing** returns the newest records first, in pages. Pass `next` as `after` to get the next page.
- **Changing** a record replaces its text and context. Leaving out the context removes it.

## Access for AI apps

An access token lets an app use the [MCP](https://modelcontextprotocol.io) server at `/mcp`, which has the tools `search` and `save_note`. It is for one person and one workspace, and does not work for the REST API. An app can ask for one, or a person creates one.

**An app asks with OAuth,** as [MCP describes it](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization). It finds the addresses it needs through the 401 answer of `/mcp`.

1. The app opens `/authorize`. Its `client_id` is the https address of [a document](https://datatracker.ietf.org/doc/draft-ietf-oauth-client-id-metadata-document/) in which it describes itself, so it does not register.
2. The page passes the parameters on to `GET /api/authorization`, which says who is asking, and shows that to the person.
3. If the person agrees, `POST /api/workspaces/{workspace_id}/authorizations` returns the `url` that brings them back to the app with a code. It works once and for 5 minutes, and is lost when Tesseract restarts.
4. The app exchanges the code at `/api/token` for an access token, which works for an hour, and a refresh token, which gets it the next two. If that answer gets lost, the app can repeat the refresh and gets the same tokens. Without a refresh for 90 days, the connection ends.

**A person creates one** for apps that cannot ask:

```js
const { secret } = await post(`${workspace}/access-tokens`, { id: uuidv7(), name: "Claude Code", read_only: false })
```

The app sends the secret as `Authorization: Bearer <secret>`. Nobody can read it again. If the answer gets lost, repeat the request with the same id: the new secret replaces the lost one. It has no end date. Both kinds end when they are deleted, or when the person loses access to the workspace.

## Trying it during development

Run `tesseract serve` with `TESSERACT_WEB_ADDRESS` set to the address in the browser. For the web page's development server that is `http://localhost:5173`, which passes requests on to port 8080. Without HTTPS, only `localhost` works.
