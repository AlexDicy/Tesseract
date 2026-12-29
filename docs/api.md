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
| `not_allowed` | 403 | The person's role in the workspace does not allow this, or it is only for administrators |
| `not_found` | 404 | It does not exist, or this person may not know that it does |
| `already_exists` | 409 | The id or account belongs to something else |
| `place_not_empty` | 409 | Move or delete what is in the place first |
| `unsupported_photo` | 415 | Ask for a JPEG, PNG or WebP file |
| `unavailable` | 503 | Try again shortly |
| `internal` | 500 | A fault in Tesseract. The cause is in its log |

**Saving can be repeated.** The caller chooses the id of a new record, place, photo, workspace or person, a UUID of version 7. If the answer to a save gets lost, send it again with the same id: you get the record that is already there. A repeated deletion answers `not_found`, which means that it worked. No request takes longer than 45 seconds, and most take well under one. Only a very long note takes several.

## Addresses that the server opens

The server sends people to these addresses of the web page:

| Address | When | Added to the address |
|---|---|---|
| `/` | After signing in with a provider | |
| `/sign-in` | Signing in with a provider failed | `?error=` |
| `/welcome#<token>` | Someone opens their invitation link | |
| `/welcome` | Linking a provider account with an invitation failed | `?error=` |
| `/settings` | Linking a provider account worked or failed | `?error=` if it failed |
| `/share` | A phone shared something, but the browser had lost the service worker that receives it | |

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

## People

`PUT /api/me` changes the person's own name. Names are unique, and only for people to recognize and type: everything is stored under the id, which never changes.

The rest is only for administrators. `GET /api/me` says whether the person is one.

```js
const { link, expires_at } = await post("/api/people", { id: uuidv7(), name: "Ben" })
```

`POST /api/people/{user_id}/invitation` gets a new link for someone who lost their passkeys. A new link replaces the one before, and nobody can read it again. `DELETE /api/people/{user_id}` withdraws the invitation of someone who has never signed in, and deletes their account.

## Records

Everything belongs to a workspace. `GET /api/workspaces` lists the person's workspaces with their role in each: a `reader` can look, an `editor` can also change records, and an `owner` can also share the workspace.

```js
const workspace = `/api/workspaces/${id}`
await post(`${workspace}/records`, { id: uuidv7(), text: "The ladder is in the garage" })
const { records } = await post("/api/search", { question: "How do I reach the attic?" })
```

- **Searching** covers all of the person's workspaces, and each record says which one it is from. `/api/workspaces/{workspace_id}/search` covers only one. The best record comes first. There is always a best one, even if nothing answers the question. `close` says how many of the first records are close to it. The others are probably about something else, but offer to show them, because a few right ones are among them.
- **Similar items.** Send the name of a new item to `/api/similar-items` before saving it, to show the closest ones that the person already has. The best one may still be something else.
- **Similar notes.** `/api/similar-notes` does the same with the `text` of a new note, so that the person can update an existing one instead. It leaves out notes that are clearly about something else, so the answer can be empty.
- **Listing** returns the newest records first, in pages. Pass `next` as `after` to get the next page.
- **Keeping a copy** on a device: `GET /api/records` lists when each record in the person's workspaces was last changed. Read what is new or different with `POST /api/records` and up to 100 `ids`, and delete what is no longer listed.
- **Changing** a record replaces everything in it. Leaving out the context, `stock` or `photo_ids` removes them.
- **Earlier versions.** Every change to the text, context or stock keeps what was there before. `GET ${workspace}/records/{record_id}/versions` returns these versions, newest first, and `POST` on `/versions/{version_id}/restore` changes the record back. Photos are not part of a version.
- **Moving** a record with `POST ${workspace}/records/{record_id}/move` and the other `workspace_id` takes its photos along, and keeps an item in the places with the same names.
- **Deleting** a record moves it to the trash for 30 days. `GET /api/trash` lists what was deleted in all of the person's workspaces, except where they are a reader, in pages like above. `POST ${workspace}/trash/{record_id}/restore` brings a record back, and `DELETE ${workspace}/trash/{record_id}` deletes it for good.
- **An item** is a record with `stock`, which says how many there are in each place: `[{ count: 3, place_id }]`. The place is null if it is unknown.

## Places

A place is inside another one, or outermost, such as a house. `GET` on `/places` returns all of them as a flat list, in which `parent_id` makes the tree. `?place_id=` on the list of records shows the items in a place and in everything inside it, and `/item-counts` says how many different ones each place has. `GET /api/places/{place_id}` finds out which of the person's workspaces a place is in. The page `/places/{place_id}` needs that, because printed labels only have the id. That address must never change.

An outermost place can have a location. The API never returns it, only `has_location`. Send where the person is to `/place-at-location` to get the known place there, or null.

## Photos

A photo is uploaded in parts, so that a lost connection costs little:

```js
const id = uuidv7()
let { received } = await post(`${workspace}/photos`, { id })
while (received < file.size) {
  const part = file.slice(received, received + 512 * 1024)
  ;({ received } = await put(`${workspace}/photos/${id}/content?offset=${received}`, part))
}
const { place_id } = await post(`${workspace}/photos/${id}/finish`, { sha256 })
```

After a failure, start again from the second line with the same id: it says how much has arrived. Then put the id into the `photo_ids` of one record. `place_id` is the known place where the photo was taken, if the photo says so. `GET` on `/photos/{photo_id}?size=small` or `large` returns a JPEG for an `<img>`.

**Codes.** QR codes, barcodes, printed serial numbers and the like are read from a photo shortly after it has arrived. `GET` on `${workspace}/records/{record_id}/codes` lists what was read from the photos of a record, and searching finds the record by it. `DELETE` on one of them forgets it for good. Codes that contain a password or other secret are left out.

A photo that no record uses is deleted a week after its upload.

## Exporting and importing

A person has one export and one import at a time. `GET /api/export` and `GET /api/import` return them, or null. Ask again every second or so while the status is `preparing`, `checking` or `importing`.

**Exporting.** `POST /api/export` with a new `id` and the `workspace_ids` prepares the file and replaces the last one. When it is `ready`, open `/api/export/{export_id}/file` as a download. It accepts ranges, so a browser can continue an interrupted one. [export-format.md](export-format.md) describes the file.

**Importing.** The file is uploaded in parts, like a photo:

```js
const id = uuidv7()
let { received } = await post("/api/import", { id, file_name: file.name, size: file.size })
while (received < file.size) {
  const part = file.slice(received, received + 512 * 1024)
  ;({ received } = await put(`/api/import/${id}/content?offset=${received}`, part))
}
```

After a failure, repeat the second line with the same id to continue. Then the file is checked:

| Status | Meaning |
|---|---|
| `uploading` | Parts are missing |
| `checking` | |
| `unreadable`, `newer_version` | The file cannot be imported. Nothing was changed |
| `ready` | `contents` says what is in it. Choose where it goes with `POST /api/import/{import_id}/start` |
| `importing` | `progress` says how far it is |
| `stopped` | It failed several times. What was imported stays, and `POST /api/import/{import_id}/retry` continues |
| `done` | |

`start` takes `workspaces: [{ from_id, to_id }]`, where `to_id` is null for a new workspace. Those that are left out are not imported. `DELETE /api/import/{import_id}` also stops a running import, and keeps what it has added.

## Access for AI apps

An access token lets an app use the [MCP](https://modelcontextprotocol.io) server at `/mcp`, which has the tools `search`, `similar_items`, `save_note`, `save_item`, `update_text`, `update_stock`, `delete`, `list_deleted`, `restore_deleted`, `list_versions`, `restore_version`, `move_to_workspace`, `view_photo` and `list_places`. It is for one person and the workspaces they choose, and does not work for the REST API. An app can ask for one, or a person creates one.

**An app asks with OAuth,** as [MCP describes it](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization). It finds the addresses it needs through the 401 answer of `/mcp`.

1. The app opens `/authorize`. Its `client_id` is the https address of [a document](https://datatracker.ietf.org/doc/draft-ietf-oauth-client-id-metadata-document/) in which it describes itself. An app without such a document sends the description to `/api/registration` first, and gets a `client_id` that contains it.
2. The page passes the parameters on to `GET /api/authorization`, which says who is asking, and shows that to the person.
3. If the person agrees, `POST /api/workspaces/{workspace_id}/authorizations` returns the `url` that brings them back to the app with a code. The workspace in the path is where the app saves unless it names another one. `other_workspace_ids` in the body lists the others that it can use, and `read_only`, `can_change_texts`, `can_see_photos`, `can_delete_and_restore` and `can_move` say what it can do. The code works once and for 5 minutes, and is lost when Tesseract restarts.
4. The app exchanges the code at `/api/token` for an access token, which works for an hour, and a refresh token, which gets it the next two. If that answer gets lost, the app can repeat the refresh and gets the same tokens. Without a refresh for 90 days, the connection ends.

**A person creates one** for apps that cannot ask:

```js
const { secret } = await post(`${workspace}/access-tokens`, { id: uuidv7(), name: "My app", read_only: false, can_change_texts: true, can_see_photos: false, can_delete_and_restore: false, can_move: false, other_workspace_ids: [] })
```

The app sends the secret as `Authorization: Bearer <secret>`. Nobody can read it again. If the answer gets lost, repeat the request with the same id: the new secret replaces the lost one. It has no end date. `PUT /api/access-tokens/{access_token_id}/rights` changes what an app can do, for both kinds. Both end when they are deleted, or when the person loses access to the workspace in the path. If they lose another one, only that one is taken away.

## Trying it during development

Run `tesseract serve` with `TESSERACT_WEB_ADDRESS` set to the address in the browser. For the web page's development server that is `http://localhost:5173`, which passes requests on to port 8080. Without HTTPS, only `localhost` works.
