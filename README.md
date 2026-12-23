# Tesseract

The mind palace: tell it things in plain words, and find them again in plain words.

- **Notes.** Save "The spare keys are with the neighbour on the second floor" and get it back by asking "who can let me in if I'm locked out?"
- **Things you own.** Photograph a tool and say where it lives. Later, "something hard to smash these nuts" finds the hammer, how many you have, and which shelf it is on.

Tesseract is a Rust program designed to run on a home NAS, with your data staying on it. Several people can use it, each with their own workspaces. Cloud AI services are an option you can switch on, never a requirement.

**Status:** notes and search work on the web page, from the command line, over [the API](docs/api.md) and in Claude. The rest follows the plan in [the architecture](docs/architecture.md).

## Try it

You need [Rust](https://rustup.rs) and [ONNX Runtime](https://github.com/microsoft/onnxruntime/releases) 1.24 or later. The first save downloads the embedding model, about 220 MB.

```sh
cargo install --path crates/cli
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
export TESSERACT_USER=ada

tesseract user add ada
tesseract save "Claw hammer, storage room, first shelf on the right" --context "Used for driving nails and breaking hard things"
tesseract search "something hard to smash these nuts"
```

`tesseract --help` lists all commands and settings. Everything is kept in the `data` folder unless you set `TESSERACT_DATA_DIR`. To use PostgreSQL with [pgvector](https://github.com/pgvector/pgvector) instead of SQLite, set `TESSERACT_DATABASE_URL`.

The command line works directly on the database and does not ask for a password: anyone with access to the database can act as any user.

## Run it on a server

You need Docker, and a domain name with HTTPS that passes requests on to port 8080. Passkeys only work on the domain they were created for, so choose one that will stay.

```sh
cp .env.example .env   # and set TESSERACT_WEB_ADDRESS
docker compose up --detach --build
docker compose exec tesseract tesseract user add ada
```

The last command prints a link that lets the new user in. It works once, for three days. If someone loses all their passkeys, `tesseract user invite` gives them a new one.

**Signing in with Google** is optional. Create an OAuth client for a web application, allow the redirect address `https://<your domain>/api/sign-in/provider/callback`, and set the client's id and secret in `.env`. Other OpenID Connect providers work too.

**Folders.** Everything is in two Docker volumes, `data` and `backups`. To use folders instead, replace the names in `compose.yaml` with their paths, and set `user:` to their owner. The data folder must be on a local disk, not on a network share.

**Backups.** The server copies the SQLite database once a day and keeps the newest 14 copies. A copy contains everyone's notes, so encrypt it before it leaves the machine. To restore one, stop Tesseract, delete `tesseract.db-wal` and `tesseract.db-shm` from the data folder, and replace `tesseract.db` with the copy. PostgreSQL is not included: back it up with its own tools.

## Use it from Claude

Under "AI apps" in the settings, choose a workspace and whether Claude can only search or also save. You get a command that adds Tesseract to [Claude Code](https://code.claude.com/docs/en/mcp). Then ask "where did I put the ladder?" or say "remember that the ladder is in the garage".

Other apps work too if they support MCP and let you enter an access token. claude.ai and the Claude phone app [need OAuth](https://claude.com/docs/connectors/building/authentication) for most accounts, which comes later in [the plan](docs/architecture.md#plan).

**What an app finds leaves your server.** Claude sends it to Anthropic as part of the conversation, even though everything else runs at home. An app cannot change or delete notes, and removing it in the settings ends its access at once.

## Development

[web/README.md](web/README.md) is about the web page. For everything else:

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# The database tests on PostgreSQL. Each test creates its own database and removes it.
TEST_POSTGRES_URL=postgres://user:password@localhost/postgres \
    cargo test -p tesseract-storage -p tesseract-server -- --ignored

# After a change to the API, writes docs/openapi.json.
UPDATE_OPENAPI=1 cargo test --test openapi

# Asks the real model the questions in tests/search_quality, and fails if search gets worse.
cargo test --release --test search_quality -- --ignored --nocapture
```
