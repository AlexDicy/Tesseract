# Tesseract

The mind palace: tell it things in plain words, and find them again in plain words.

- **Notes.** Save "The spare keys are with the neighbour on the second floor" and get it back by asking "who can let me in if I'm locked out?"
- **Things you own.** Photograph a tool and say where it lives. Later, "something hard to smash these nuts" finds the hammer, how many you have, and which shelf it is on.

Tesseract is a Rust program designed to run on a home NAS, with your data staying on it. Several people can use it, each with their own workspaces. Cloud AI services are an option you can switch on, never a requirement.

**Status:** notes and search work from the command line. The rest follows the plan in [the architecture](docs/architecture.md).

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

## Development

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test

# The storage tests on PostgreSQL. Each test creates its own database and removes it.
TEST_POSTGRES_URL=postgres://user:password@localhost/postgres cargo test -p tesseract-storage -- --ignored

# Asks the real model the questions in tests/search_quality, and fails if search gets worse.
cargo test --release --test search_quality -- --ignored --nocapture
```
