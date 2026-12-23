# Web page

Vue, TypeScript and Tailwind CSS. The Rust program includes the result of `npm run build` when it is compiled, so build the page first.

```sh
npm ci
npm run build && cargo build --release --package tesseract-cli
```

## Development

```sh
TESSERACT_WEB_ADDRESS=http://localhost:5173 tesseract serve   # in one terminal
npm run dev                                                   # in another

npm run types && npm run lint && npm test
npm run format      # fixes what it can
npm run api-types   # after a change to docs/openapi.json
```

`npm run e2e` tests the whole program in a real browser with a virtual passkey. It needs Tesseract at `http://localhost:8080`, by default from [the container](../README.md#development). For one that runs without Docker, set `TESSERACT_COMMAND` to its program. Most tests add a user.

## Code

```
src/
  api/          Typed requests and errors. schema.d.ts is generated
  components/   Building blocks that know nothing about notes, places or users
  authorize/    Asks whether an app may use the notes
  notes/        Search, list and editor of notes and items, their earlier versions, and what is not saved yet
  installation/ Installing on a phone, and changing to a new version
  labels/       Printing labels with a QR code for places
  offline/      Searching and saving without a connection: the copy, what waits to be sent, and the connection itself
  photos/       Choosing, uploading and showing photos
  places/       Houses, rooms and shelves, how many items are in them, and the location
  sign-in/      Signing in, and invitations
  service-worker/  Opens the page and shows photos without a connection, sends what is waiting, and receives what is shared
  sharing/      What was shared from other apps, until it is saved
  settings/     AI apps, people, ways to sign in, signed-in browsers and account
  transfer/     Exporting and importing workspaces as a file
  trash/        Deleted notes and items, and restoring them
  workspaces/   The current workspace, sharing, and which ones an app may use
  testing/      Opens the app in tests, with invented answers from the server
e2e/            Tests of the whole program
```

- **Requests** are in the `queries.ts` of each folder. [TanStack Query](https://tanstack.com/query) keeps the answers and repeats what fails for a moment.
- **Without a connection,** queries that use `orFromCopy` answer from this device, and `saveNote` and `savePlace` keep what can't be sent. Other queries and changes wait.
- **The service worker** only exists in the built page, not in `npm run dev`. `build-service-worker.ts` tells it which files belong to the page.
- **Colours** are named after their use in `src/style.css`, each with a light and a dark value.
- **Tests** open a page and use it like a person would. A component gets its own only for behaviour that no page test shows.
