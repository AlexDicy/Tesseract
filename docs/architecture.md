# Architecture

Status: proposed, 22 December 2026. Nothing is built yet.

## Summary

Tesseract is one Rust program in one container, made to run on a NAS. It keeps everything in a database plus a folder of photos: SQLite by default, or PostgreSQL if you already run one. Several people can use it, each with their own workspaces. Search works by meaning, runs on the NAS, and should use as little memory and power as it can.

| Question | Answer |
|---|---|
| Do we need machine learning? | Yes, but only a ready-made embedding model. There is nothing to train. |
| Do we need a vector database? | No. We store vectors, but an extension of the ordinary database handles them at this size. |
| Is fuzzy search enough? | No. It finds typos, not meaning. |
| Do we need a GPU or a cloud service? | No. Both are optional, and only for describing photos. |

An embedding model turns a text into a list of numbers (a vector) so that texts with similar meanings end up close together. That is how "smash these nuts" can find a hammer without sharing a word with it.

## What we tested

**Words against meaning.** We asked 18 English questions that were worded differently from the 40 saved records. Fuzzy matching and keyword search each put the right record first once.

**Which model.** We then compared multilingual models on 48 records, 8 of them in Italian. Each cell shows how often the right record came first.

| Model | English, other words (18) | Same words or typos (12) | Italian questions, English records (18) | Italian records (10) | Memory | Time per question |
|---|---|---|---|---|---|---|
| **EmbeddingGemma, 4-bit** | **16** | **12** | **13** | **8** | **463 MB** | **51 ms** |
| EmbeddingGemma, 8-bit | 16 | 12 | 15 | 8 | 1,450 MB | 258 ms |
| Multilingual MiniLM | 12 | 11 | 9 | 7 | 564 MB | 12 ms |
| Multilingual E5 small | 12 | 11 | 3 | 3 | 578 MB | 15 ms |

Time is on one core of a cloud machine. We also tried Qwen3-Embedding-0.6B, but it did not finish within two minutes on three cores, so it is too heavy for this purpose.

Four results shaped the design:

1. **EmbeddingGemma in its 4-bit version is the best fit.** It uses the least memory, and only the much heavier 8-bit version finds more.
2. **Records need context.** With only a name and a place, 12 of the 18 English questions found the right record first. With a sentence of context, such as what a tool is used for, it was 16. The hammer went from third to first for "some hard tool I can use to smash these nuts". Context works best joined to the record's own text; as a separate vector it scored 14.
3. **Keywords should only nudge the ranking.** In the first round, giving keyword results the same weight as meaning made the ranking worse. With EmbeddingGemma, a small bonus changed almost nothing, so its main use is exact names and serial numbers.
4. **A similarity score cannot say "you already own this".** The weakest correct match scored 0.46, and the strongest wrong one 0.47. No cut-off separates them.

This is a small set, and the same person wrote the records, the context and the questions. Treat the numbers as direction, not as expected accuracy.

## Overview

```mermaid
flowchart LR
  web[Web page and phone camera] --> api[REST API]
  claude[Claude and other AI apps] --> mcp[MCP server]
  api --> core[Core: save, search, items]
  mcp --> core
  core --> db[(SQLite or PostgreSQL)]
  core --> photos[(Photo folder)]
  core --> embed[Embedding model on the NAS]
  core -. optional .-> vision[Photo describer: local or cloud]
```

The REST API and the MCP server are thin. Both call the same core, so a search gives the same answer everywhere. MCP (Model Context Protocol) is the standard that lets Claude use outside tools.

## Data

| Table | Holds |
|---|---|
| `users` | Accounts and their login details |
| `workspaces` | Separate collections, each with its own records, places and photos |
| `memberships` | Who can use which workspace, as owner, editor or reader |
| `records` | Every entry: its kind (`note` or `item`), the user's text, its context, language and dates |
| `places` | Places inside places, such as a house > storage room > first shelf on the right. A house can have coordinates |
| `stock` | How many of an item are in each place |
| `photos` | File name, checksum, and the record it belongs to |
| `embeddings` | The vector, plus the model and version that made it |
| `jobs` | Work still to do in the background, such as describing a photo |

- **Context** is one optional free-text field on any record. For a tool, the draft says what it is used for. For a note, it can hold a few words you might search with later. It is marked as drafted or written by you, and it never changes your original text.
- **Counts are stored per place.** "You have 3" can then become "2 on the first shelf on the right, 1 in the garage".
- **Each vector records its model.** Changing models means recalculating vectors in the background, not losing data.

## Users and workspaces

Every user starts with a private workspace. They can create more and invite others, for example to share the tools of a household while keeping their own notes private.

Every record, place, photo and vector belongs to exactly one workspace. Core functions only accept a workspace that has already been checked against the user's memberships, so code that forgets the check does not compile. Tests try to read another workspace's data through every endpoint and MCP tool, on both databases.

## Places

"You have a saw" is not much help if the saw is in another house. So the top level of a place is a house or other site, and it matters in every answer:

> You have one, but not here: it is in the garage of the other house.

When you save something, the web page can ask the browser for your location and suggest the nearest known house. You then pick the room and shelf. If no known house is near, it offers to add one. Choosing the house by hand always works too.

**Why the browser and not the photo?** Phones often remove the location from a photo before a web page receives it. Android's [photo picker strips it](https://www.androidauthority.com/android-photo-picker-location-3683074/), and iPhones leave it out unless you [choose to include it](https://bugs.webkit.org/show_bug.cgi?id=257534) when picking the photo. If a photo does contain a location, Tesseract uses it as the suggestion.

**This needs HTTPS.** Browsers [only share a location with a secure page](https://developer.chrome.com/blog/geolocation-on-secure-contexts-only), so opening the NAS by a plain `http://` address will not work for this. There are two good ways to get HTTPS without opening the NAS to the internet:

- **Your own domain with Caddy.** Its [DNS challenge](https://caddyserver.com/docs/automatic-https) gets a trusted certificate without any open port. Your DNS provider needs a Caddy plugin.
- **Tailscale.** It gives the NAS a [trusted certificate](https://tailscale.com/docs/integrations/web-servers/caddy/caddy-certificates) on a private network, which your phone can also reach away from home.

Without HTTPS everything else still works, and you choose the house by hand.

**Coordinates are private.** They are rounded to about 100 metres and stay in the database. They are removed from any copy of a photo that is shared or sent to a cloud service, and are never included in MCP results; those only give the place's name.

## Saving

**A note** is stored and searchable at once: text in, vector calculated, done.

**An item from a photo** takes a confirmation step:

1. You upload the photo, and the page suggests the house.
2. The photo describer drafts a name, context and count.
3. Tesseract looks for similar items: "You already have a claw hammer. Is this another one?"
4. You correct the draft, choose the place and save.

The confirmation matters because a model can misread a photo, and a wrong count or name would be trusted later. Without a photo describer, you type the name and context yourself and everything else works the same.

## Searching

1. Calculate the vector of the question.
2. Score every record in the workspace by closeness in meaning.
3. Add a small bonus for matching keywords, ignoring filler words. Rare words, such as a brand or serial number, count more.
4. Return the best results with their place, count and photo.

**"Do I already own this?"** goes one step further, because ranking always returns something, even when you own nothing similar.

| Where you ask | Who judges the closest items |
|---|---|
| Claude, over MCP | Claude itself |
| Web page, with a language model set up | The local or cloud model from the settings |
| Web page in desktop Chrome | Optionally, Chrome's built-in model |
| Web page otherwise | You: it shows "closest things you own" and claims nothing |

Chrome's [built-in Gemini Nano](https://developer.chrome.com/docs/ai/prompt-api) is free and keeps the data on the computer. It is an extra, not something to rely on: it needs desktop Chrome 148 or later and 22 GB of free disk, does not run on phones, and does not list Italian among its languages.

## Technology

| Part | Choice | Why |
|---|---|---|
| Language | Rust | Compiled, light on memory, and strict about mistakes |
| Web API | [axum](https://github.com/tokio-rs/axum) | Widely used and small |
| Database access | [sqlx](https://github.com/launchbadge/sqlx) | One library for SQLite and PostgreSQL |
| SQLite | FTS5 for keywords, [sqlite-vec](https://github.com/asg017/sqlite-vec) for vectors | One file, no server to run |
| PostgreSQL | Built-in text search, [pgvector](https://github.com/pgvector/pgvector) for vectors | For people who already run it, or want many users |
| Embeddings | [fastembed](https://github.com/Anush008/fastembed-rs) with EmbeddingGemma, 4-bit | Runs inside the program, without a GPU |
| Photo describer | Off, local through Ollama, or Claude | Loaded only when a photo arrives |
| MCP | [rmcp](https://github.com/modelcontextprotocol/rust-sdk), the official Rust library | Served by the same program as the API |
| Web page | HTML from the server, with a little JavaScript for the camera and location | Works on a phone, no separate build |
| Packaging | Docker Compose, for x86 and ARM | What most NAS systems support |

A quick trial confirmed that sqlx, FTS5 and sqlite-vec work together from Rust, including vectors separated by workspace. PostgreSQL, fastembed and rmcp have not been tried yet.

**Two databases, one behaviour.** The core talks to a `Storage` interface with two implementations, and the same tests run against both. The database only reports which records match and how close they are. The ranking happens in the core, so both give the same order. An export and import command moves a collection from one to the other.

**Speed.** sqlite-vec compares the question with every vector. This took 16 ms for 10,000 records and 160 ms for 100,000, using vectors a third larger than ours on a 4-core cloud machine.

**Young parts.** sqlite-vec is at 0.1.9, and the library that fastembed uses to run models (`ort`) is still a release candidate. We pin both versions. Vectors can always be recalculated from the text, so neither holds the only copy of anything.

**Model licence.** EmbeddingGemma comes under Google's [Gemma terms](https://ai.google.dev/gemma/terms), not a standard open-source licence. Tesseract downloads the model on first start and does not include it in the repository. Multilingual MiniLM remains selectable for anyone who prefers it.

## Running on a NAS

The reference machine is a home-built NAS with about 6 GB of memory to spare. That is a ceiling, not a target.

| Part | When it uses memory | Size |
|---|---|---|
| Embedding model | Always | 463 MB, measured from Python |
| Program and database | Always | Not measured. Goal: under 700 MB in total with the model |
| Local photo describer, if turned on | Only while describing photos, then unloaded | About 4 GB, estimated from the 3.3 GB download of [Qwen3.5 4B](https://ollama.com/library/qwen3.5:4b) |

- **Describing a photo is the only heavy job.** PhotoPrism's documentation reports [10 seconds to over a minute per request without a GPU](https://docs.photoprism.app/user-guide/ai/ollama-models/). It runs in the background, one photo at a time, with a limit on CPU cores, so it does not disturb other services.
- **A GPU can be turned on.** It would make photo descriptions faster and move their memory use to the card, but costs power. Ollama [supports cards as old as the GTX 10 series](https://docs.ollama.com/gpu).
- **An SQLite database must be on the NAS's own disks.** Its write-ahead log [does not work over a network share](https://www.sqlite.org/wal.html).
- **Nightly backups** use the database's own backup command, because copying a live database file can produce a broken copy.

## Optional cloud services

Models sit behind small interfaces, `Embedder`, `PhotoDescriber` and `Judge`, chosen in the settings. The default configuration makes no calls to outside services after the embedding model is downloaded.

If you turn on Claude for photos, only the photo and the instruction are sent, never your notes. If you also turn it on for "do I already own this?", the closest items are sent too. Anthropic [does not offer an embedding model](https://platform.claude.com/docs/en/build-with-claude/embeddings), so cloud embeddings would need another provider. We leave them out until someone needs them.

Data retention differs by model. Claude Opus 5.6 is on Anthropic's list of [models whose inputs are kept for at least 30 days](https://support.claude.com/en/articles/15425695-covered-models). Sonnet 5.6 and Haiku 5.5 are not on that list, and cost less. The settings page should state this next to the choice.

## Claude and other AI apps

The MCP server offers a small set of tools: `search`, `save_note`, `find_items`, `update_item` and `list_places`. Deleting stays on the web page, where a person confirms it. An access token belongs to one user and one workspace.

- **At home,** Claude Code connects to the NAS address with an access token.
- **From claude.ai or the phone app,** the server [must be reachable from the internet](https://www.claude.com/docs/connectors/building) and should use OAuth sign-in. That needs a tunnel or reverse proxy, so it comes last in the plan.

Search results given to Claude are sent to Anthropic as part of the conversation, even when everything else runs at home. This is unavoidable, so the setup guide must say it clearly.

## Security and privacy

- **No secrets in the repository.** Settings come from environment variables or Docker secrets. An `.env.example` lists the names only, and an automated check for leaked secrets runs on every push.
- **No personal data in the repository.** Tests and examples use invented records. The database, photos and backups are ignored by git.
- **Tesseract is not a password manager.** It checks new notes for private keys, recovery phrases and common API keys, and refuses to save them. It should remember where the secret is kept, not the secret.
- **Every request needs a login or a token,** also on the home network. Tokens are stored hashed, can be revoked, and can be read-only.
- **Data at rest** relies on the NAS's volume encryption, and backups are encrypted before they leave the NAS. Encrypting the database itself would add little, because the key would sit on the same machine.
- **Saved text is data, not instructions.** MCP results are labelled as such, so that an AI is less likely to follow instructions hidden in a note.

## Code layout

```
crates/
  core/        Records, places, workspaces, saving, searching. No HTTP, no SQL.
  storage/     SQLite and PostgreSQL, migrations, photo files
  models/      Embedder, photo describers, judge
  server/      REST API, MCP tools, web page, settings
  cli/         Import, export, backup, search from a terminal
tests/
  search_quality/   Invented records and questions, scored on every change
```

`core` defines the interfaces, and the other crates implement or use them. `core` never depends on the others.

## Plan

1. **Search core.** Users, workspaces, notes and search on SQLite, with a command line. Measure memory on the NAS.
2. **PostgreSQL.** The same tests pass on both databases.
3. **API, login and container.** Running on the NAS with backups and HTTPS.
4. **MCP server at home.** Claude can save and search.
5. **Items.** Places, counts and photos, with the web page and location suggestions.
6. **"Do I already own this?"** Including the optional language models.
7. **Access from outside.** OAuth, for claude.ai and the phone.

## Open question

Which licence should the public repository use?
