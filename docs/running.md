# Running Tesseract

The [README](../README.md) explains how to install and upgrade it.

## Settings

Set these in `.env`, then run `docker compose up --detach`. Removing a line goes back to the default.

| Setting | What it does |
| --- | --- |
| `TESSERACT_WEB_ADDRESS` | Where people open Tesseract. Required. |
| `TESSERACT_PORT` | The port on this machine, instead of 8080. |
| `TESSERACT_VERSION` | The image tag, such as `1.0.0` to stay on that version. |
| `TESSERACT_PHOTO_SEARCH=true` | Also finds things by how they look, such as "blue toolbox with a yellow handle". Needs about 420 MB more memory and downloads about 315 MB. |
| `TESSERACT_SEARCH_MODEL=embeddinggemma-300m-q8` | Finds a little more, but needs about 1.5 GB of memory instead of 0.3 and four times as long per search. |
| `TESSERACT_DATABASE_URL` | A PostgreSQL database with [pgvector](https://github.com/pgvector/pgvector), instead of SQLite. |

The server prepares existing photos and notes for the two search settings in the background, and search keeps working meanwhile.

**Folders.** Everything is in the volumes `data` and `backups`. To use folders instead, replace the names in `compose.yaml` with their paths, and set `user:` to their owner. The data folder must be on a local disk, not on a network share.

## People

The first user is the administrator, who can invite people and make new sign-in links under "People" in the settings. A link works once, for three days. Whoever has it can sign in as that person, so everyone must be able to trust the administrator.

If you lose your own passkeys, run `tesseract user invite` in the container. `tesseract user promote` and `demote` change who is an administrator.

**Google** and other OpenID Connect providers are optional. Create an OAuth client for a web application with the redirect address `https://<your domain>/api/sign-in/provider/callback`, and set its id and secret as in [.env.example](../.env.example).

## Phones

- **Android:** choose "Install" in the settings. In Chrome and Samsung Internet, you can then share text, links and photos to Tesseract from other apps.
- **iPhone and iPad:** choose "Add to Home Screen" in the share menu. Sharing from other apps [is not supported there](https://bugs.webkit.org/show_bug.cgi?id=194593).

Without a signal, search only compares words. What you save is sent once there is a connection, on an iPhone when you open Tesseract again.

## Backups

The server keeps the newest 14 daily copies of the SQLite database. They contain everyone's notes, so encrypt them before they leave the machine.

Back up yourself:

- **Photos:** the folder `photos` in `data`. Its files never change, so you can copy them at any time. They may say where they were taken.
- **PostgreSQL:** with its own tools, also before an upgrade.

To restore a copy, which loses everything saved since:

```sh
docker compose stop
docker run --rm --volumes-from "$(docker compose ps --all --quiet tesseract)" busybox \
    sh -c 'rm -f /data/tesseract.db-* && cp -p /backups/<copy> /data/tesseract.db'
docker compose up --detach
```

**Going back to an older version.** Before an upgrade changes an SQLite database, Tesseract saves a copy such as `tesseract-before-update-3.db` with the backups. Restore it and set `TESSERACT_VERSION` to the version you had. These copies are never deleted automatically.

## Moving

**Workspaces:** "Export and import" in the settings makes one ZIP file that you can import into another Tesseract. It leaves out the trash, people and connected apps. It is not encrypted.

**Everything, to another machine:** stop Tesseract, copy the `data` volume, and start it there with the same `.env`. Passkeys keep working if the address stays the same.

**From SQLite to PostgreSQL:** set `TESSERACT_DATABASE_URL` to a new database, then copy everything while the server is stopped. The photos stay in `data`.

```sh
docker compose stop
docker compose run --rm tesseract copy-to-postgres
docker compose up --detach
```

If the copy fails, the new database stays empty and you can try again.

## Without Docker

You need [Rust](https://rustup.rs), CMake, a C++ compiler and [ONNX Runtime](https://github.com/microsoft/onnxruntime/releases) 1.24 or later. The first use downloads the models, about 240 MB.

```sh
cargo install --path crates/cli
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
export TESSERACT_USER=ada

tesseract user add ada
tesseract save "Claw hammer, storage room, first shelf on the right"
tesseract search "something hard to smash these nuts"
```

`tesseract --help` lists all commands and settings. The command line works directly on the database without a password, so anyone who can open the database can act as any user.
