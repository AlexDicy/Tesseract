# Tesseract

The mind palace: tell it things in plain words, and find them again in plain words.

- **Notes.** Save "The spare keys are with the neighbour on the second floor" and get it back by asking "who can let me in if I'm locked out?"
- **Things you own.** Photograph a tool and say where it lives. Later, "something hard to smash these nuts" finds the hammer, how many you have, and which shelf it is on. When you add something, it shows the closest things you already own, so you can raise the count instead. Photograph its label too, and you can search for the serial number or barcode later.

Tesseract is a Rust program designed to run on a home NAS, with your data staying on it. Several people can use it, each with their own workspaces. Cloud AI services are an option you can switch on, never a requirement.

**Status:** notes, items with places and photos, and search work on the web page, over [the API](docs/api.md) and in AI apps such as Claude. The command line can save notes and search everything. The rest follows the plan in [the architecture](docs/architecture.md).

## Install

You need Docker on a 64-bit Intel, AMD or ARM machine, and a domain name with HTTPS that passes requests on to port 8080 of that machine. Passkeys only work on the domain they were created for, so choose one that will stay.

In a new folder, download [compose.yaml](compose.yaml):

```sh
curl -O https://raw.githubusercontent.com/AlexDicy/Tesseract/main/compose.yaml
```

Next to it, create a file called `.env` with your address. To use a port other than 8080, remove the `#` and set it:

```sh
TESSERACT_WEB_ADDRESS=https://tesseract.example
#TESSERACT_PORT=9000
```

Then start Tesseract and add yourself:

```sh
docker compose up --detach
docker compose exec tesseract tesseract user add ada
```

The last command prints a link that lets you in. It works once, for three days.

**Inviting others.** The first user is the administrator, and invites people under "People" in the settings. If someone loses all their passkeys, the administrator gets a new link for them there. Whoever has a link can sign in as that person, so everyone must be able to trust the administrator. If you lose your own, use `tesseract user invite`. To choose other administrators, use `tesseract user promote` and `demote`.

**More settings** are listed in [.env.example](.env.example).

**A larger search model** finds a little more, but needs about 1.5 GB of memory instead of 0.3 and four times as long per search. To use it, set `TESSERACT_SEARCH_MODEL=embeddinggemma-300m-q8` in `.env` and run `docker compose up --detach`. The server then prepares all notes in the background, and search uses the old model until that is done. Removing the line changes back in the same way.

**Searching by photo** finds things by how they look, such as "blue toolbox with a yellow handle", even if you wrote little about them. It is off by default, because it needs about 420 MB more memory. To turn it on, set `TESSERACT_PHOTO_SEARCH=true` in `.env` and run `docker compose up --detach`. The server then downloads about 315 MB and prepares all photos in the background, which takes several seconds each. Removing the line turns it off again.

**Signing in with Google** is optional. Create an OAuth client for a web application, allow the redirect address `https://<your domain>/api/sign-in/provider/callback`, and set the client's id and secret in `.env`. Other OpenID Connect providers work too.

**Folders.** Everything is in two Docker volumes, `data` and `backups`. Photos are in the folder `photos` in `data`. To use folders instead, replace the names in `compose.yaml` with their paths, and set `user:` to their owner. The data folder must be on a local disk, not on a network share.

## Upgrade

```sh
docker compose pull && docker compose up --detach
```

Your data stays, and the database is updated when the new version starts. This gets every new version up to the next major one, such as 1.0, which may need something from you: its [release notes](https://github.com/AlexDicy/Tesseract/releases) will say what. To stay on one version, set `TESSERACT_VERSION=0.1.0` in `.env`: it chooses which tag of the image `compose.yaml` uses.

**Going back.** Before an upgrade changes an SQLite database, Tesseract saves a copy such as `tesseract-before-update-3.db` with the backups. Older versions cannot open the changed database, so set `TESSERACT_VERSION` to the version you had and restore that copy. Tesseract never deletes these copies, so remove them when you no longer need them.

## Backups

The server copies the SQLite database once a day and keeps the newest 14 copies. A copy contains everyone's notes, so encrypt it before it leaves the machine. PostgreSQL is not included: back it up with its own tools, also before an upgrade.

**Photos are not included either.** Add the folder `photos` in `data` to your own backups. Its files never change after the upload, so they can be copied at any time. Original photos may say where they were taken.

To restore a copy, which loses everything saved since, put its name in the third line:

```sh
docker compose stop
docker run --rm --volumes-from "$(docker compose ps --all --quiet tesseract)" busybox \
    sh -c 'rm -f /data/tesseract.db-* && cp -p /backups/<copy> /data/tesseract.db'
docker compose up --detach
```

The folder `transfers` in `data` only holds prepared exports and uploaded imports, so it needs no backup.

**Deleted by mistake?** Notes and items stay in the trash for 30 days, with their photos. Restore them from the trash in the settings, without a backup.

## Export and import

"Export and import" in the settings gives you your workspaces as one ZIP file: notes, items, places, photos, codes and earlier versions, but not the trash. You can keep it, or import it into another Tesseract where you have an account. Importing the same file again adds nothing twice. The [format](docs/export-format.md) is simple enough for other programs to read.

**The file is not encrypted.** Whoever has it can read everything in it, and photos may say where they were taken. It holds nothing about people, passkeys or connected apps.

**To move everything with all its people to another machine,** stop Tesseract, copy the `data` folder or volume, and start it there with the same `.env`. Passkeys keep working if the address stays the same.

**To change from SQLite to PostgreSQL,** set `TESSERACT_DATABASE_URL` in `.env` to a new database, then copy everything while the server is stopped:

```sh
docker compose stop
docker compose run --rm tesseract copy-to-postgres
docker compose up --detach
```

If the copy fails, the new database stays empty and you can try again. The photos stay in the data folder, and so does the SQLite database, which you can delete later.

## Install it on a phone

- **Android:** open Tesseract in Chrome and choose "Install" in the settings, or "Install app" in Chrome's menu. Tesseract then also appears when you share text, links or photos from other apps. Text becomes a new note and photos a new item, which you can complete before saving. This works in Samsung Internet too. Firefox does not support sharing into web apps.
- **iPhone and iPad:** choose "Add to Home Screen" in the browser's share menu. Everything works except sharing from other apps, which [Apple's browser does not support](https://bugs.webkit.org/show_bug.cgi?id=194593).

**Without a signal,** you can still open Tesseract, search and save. Each device keeps a copy of your notes and items with small photos, and sends what you saved once there is a connection. On Android this also works when Tesseract is closed by then, on an iPhone when you open it again. Searching only compares words in the meantime.

## Use it from AI apps

Tesseract works with AI apps that support [MCP](https://modelcontextprotocol.io), the standard for giving them tools. Add the address `https://<your domain>/mcp` to the app, sign in to Tesseract, and choose what the app can use.

- **claude.ai and the Claude phone app:** open [Connectors](https://claude.ai/customize/connectors) on claude.ai and add a custom connector. If it asks, choose "Sign in now" and "Use Claude's published identity". The phone app then has it too.
- **Claude Code:** run `claude mcp add --transport http --scope user tesseract https://<your domain>/mcp`, then `claude mcp login tesseract`.
- **ChatGPT:** open [Plugins](https://chatgpt.com/plugins) and [add a custom MCP server](https://developers.openai.com/api/docs/guides/developer-mode).
- **Gemini:** open Connected Apps in the settings on [gemini.google.com](https://gemini.google.com) and [add a custom app](https://support.google.com/gemini/answer/17209137). Google offers this in only some countries.
- **Mistral:** add a [custom MCP connector](https://docs.mistral.ai/vibe/work/connectors/mcp-connectors).
- **Other apps:** look for "MCP server", "connector" or "custom app". For apps that cannot sign in, create an access token under "AI apps" in the settings.

Apps on the web and on phones connect from their company's servers, so your domain must be reachable from the internet over IPv4, without another sign-in in front of it. Apps that run on your computer, such as Claude Code, also work if only your own network can reach Tesseract.

Then ask "where did I put the ladder?" or "do I already have a ladder?", say "remember that I have two ladders in the garage", or correct it later with "one of the ladders is in the attic now". If a new note is about the same thing as an existing one, the app updates that one and tells you what it changed. Earlier versions are kept, so you can undo it. You can also say "delete the note about the ladder", "bring back what I deleted yesterday" or "move this to the family workspace".

**What an app finds leaves your server.** The app sends it to the company that runs it, as part of the conversation, even though everything else runs at home. For each app, you choose:

- **Which workspaces it can use.** It can find all notes and items in them, with their places and the codes that were read from photos.
- **Whether it can see photos.** It gets small copies that do not say where the photo was taken. Not every app shows them to its model.
- **Whether it can save, or only search.** An app that saves can add notes and items, and change how many items are where.
- **Whether it can change texts** that are saved already.
- **Whether it can delete and restore.** Deleted notes and items stay in the trash for 30 days, and no app can delete them for good. It can also see earlier versions and go back to one.
- **Whether it can move** notes and items to another workspace that it can use. Everyone in that workspace can then see them.

You can change this at any time under "AI apps" in the settings, except for the workspaces: for these, connect the app again. Apps that you connected before one of these choices existed cannot do it until you allow it there. Removing an app ends its access at once.

**If an app does not know something new after an upgrade,** start a new conversation. Some apps keep their list of tools for a while, claude.ai [for hours](https://github.com/anthropics/claude-ai-mcp/issues/45). Removing Tesseract from the app and adding it again can help.

## Use it without Docker

You need [Rust](https://rustup.rs), CMake, a C++ compiler and [ONNX Runtime](https://github.com/microsoft/onnxruntime/releases) 1.24 or later. The first save downloads the embedding model, about 220 MB, and the server another 23 MB to read labels in photos.

```sh
cargo install --path crates/cli
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
export TESSERACT_USER=ada   # your name, also after changing it in the settings

tesseract user add ada
tesseract save "Claw hammer, storage room, first shelf on the right" --context "Used for driving nails and breaking hard things"
tesseract search "something hard to smash these nuts"
```

`tesseract --help` lists all commands and settings. Everything is kept in the `data` folder unless you set `TESSERACT_DATA_DIR`. To use PostgreSQL with [pgvector](https://github.com/pgvector/pgvector) instead of SQLite, set `TESSERACT_DATABASE_URL`.

The command line works directly on the database and does not ask for a password: anyone with access to the database can act as any user.

## Development

[web/README.md](web/README.md) is about the web page. For everything else:

```sh
# Runs your own code in the container.
docker build --tag ghcr.io/alexdicy/tesseract:dev .
TESSERACT_VERSION=dev docker compose up --detach

cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# The database tests on PostgreSQL. Each test creates its own database and removes it.
TEST_POSTGRES_URL=postgres://user:password@localhost/postgres \
    cargo test -p tesseract-storage -p tesseract-server -p tesseract-transfer -- --ignored

# After a change to the API, writes docs/openapi.json.
UPDATE_OPENAPI=1 cargo test --test openapi

# Asks the real model the questions in tests/search_quality, and fails if search gets worse.
cargo test --release --test search_quality -- --ignored --nocapture

# Checks the language correction. With UPDATE_LANGUAGES=1, calculates it again after a change to
# crates/models/languages.toml.
cargo test --release --test languages -- --ignored

# Reads the serial number in a photo of a label with the real model.
cargo test --release --test label_reader -- --ignored

# Finds photos by what they show with the real model.
cargo test --release --test photo_model -- --ignored --nocapture
```

To release a version, set it in `Cargo.toml`, run the `UPDATE_OPENAPI` command above, which also updates `Cargo.lock`, and push the commit. Then [create a release](https://github.com/AlexDicy/Tesseract/releases/new) with a new tag such as `v0.1.0`, or push the tag. [A workflow](.github/workflows/release.yml) publishes the image. People install with the `compose.yaml` on main, so it must always work with the newest release.
