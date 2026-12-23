# Development

[web/README.md](../web/README.md) is about the web page. For everything else:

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

## Releasing

1. Set the version in `Cargo.toml` and run the `UPDATE_OPENAPI` command above, which also updates `Cargo.lock`.
2. [Create a release](https://github.com/AlexDicy/Tesseract/releases/new) with a new tag such as `v1.0.0`. [A workflow](../.github/workflows/release.yml) then publishes the image.

People install with the `compose.yaml` on main, so it must always work with the newest release. For a new major version, change its default tag on a branch, release from there, and merge it once the image is published.
