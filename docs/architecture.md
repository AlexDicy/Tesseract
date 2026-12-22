# Architecture

Status: proposed, 22 December 2026. Nothing is built yet.

## Summary

Tesseract is one Python application in one container, made to run on a NAS. It stores everything in a single SQLite database plus a folder of photos. Search combines matching by meaning with matching by words, and both run on the NAS. It should use as little memory and power as it can, because a NAS has other work to do.

| Question | Answer |
|---|---|
| Do we need machine learning? | Yes, but only a ready-made embedding model. There is nothing to train. |
| Do we need a vector database? | No. We store vectors, but an SQLite extension handles them at this size. |
| Is fuzzy search enough? | No. It is good for typos, so it stays as a helper. |
| Do we need a cloud service? | No. Photo descriptions can use one if you choose. |

An embedding model turns a text into a list of numbers (a vector) so that texts with similar meanings end up close together. That is how "smash these nuts" can find a hammer without sharing a word with it.

## What we tested

We compared the approaches on 40 short records (20 notes, 20 tools) and 30 English queries. Each cell shows how often the right record came first.

| Approach | Asked in other words (18) | Same words (6) | Typos (6) |
|---|---|---|---|
| Fuzzy matching | 1 | 6 | 4 |
| Keyword search | 1 | 6 | 1 |
| Letter-triple (trigram) search | 1 | 6 | 6 |
| Meaning, tools saved with a name and place only | 10 | 6 | 5 |
| Meaning, tools also saved with a "used for" description | 13 | 6 | 5 |
| Meaning with descriptions, plus a small keyword bonus | 15 | 6 | 5 |

Four results shaped the design:

1. **Tools need a description of what they are for.** Saved as only "Claw hammer, storage room", the hammer came 11th for "some hard tool I can use to smash these nuts". With a "used for" sentence it came first.
2. **Keywords should only nudge the ranking.** The common method of merging the two result lists with equal weight (reciprocal rank fusion) put 10 of 18 first, worse than meaning alone. Filler words such as "the" and "where" caused much of the damage.
3. **The model must be multilingual.** The test model, all-MiniLM-L6-v2, is English-only and put none of six Italian queries first.
4. **A similarity score cannot say "you already own this".** "Chainsaw" scored 0.46 against a hand saw, while "shop vac" scored only 0.36 against the vacuum it should match. No cut-off separates the two.

This is a small set, and the same person wrote the records, descriptions and queries. The bonus weight was also chosen on it. Treat the numbers as direction, not as expected accuracy.

## Overview

```mermaid
flowchart LR
  web[Web page and phone camera] --> api[REST API]
  claude[Claude and other AI apps] --> mcp[MCP server]
  api --> core[Core: save, search, items]
  mcp --> core
  core --> db[(SQLite)]
  core --> photos[(Photo folder)]
  core --> embed[Embedding model on the NAS]
  core -. optional .-> vision[Photo describer: local or cloud]
```

The REST API and the MCP server are thin. Both call the same core, so a search gives the same answer everywhere. MCP (Model Context Protocol) is the standard that lets Claude use outside tools.

## Data

| Table | Holds |
|---|---|
| `memories` | Every record: its kind (`note` or `item`), the user's original text, language and dates |
| `items` | For things you own: name, category, and the "used for" description |
| `locations` | Places inside places, such as storage room > right side > first shelf |
| `stock` | How many of an item are in each location |
| `photos` | File name, checksum, and the item it belongs to |
| `embeddings` | The vector, plus the model and version that made it |
| `jobs` | Work still to do in the background, such as describing a photo |

- **The original text is never overwritten.** Generated descriptions live in their own column, marked as generated, and can be edited or regenerated.
- **Counts are stored per location.** "You have 3" can then become "2 on the first shelf on the right, 1 in the garage".
- **Each vector records its model.** Changing models means recalculating vectors in the background, not losing data.

## Saving

**A note** is stored and searchable at once: text in, vector calculated, done.

**An item from a photo** takes a confirmation step:

1. The photo is uploaded from the web page. Location metadata (GPS) is stripped.
2. The photo describer drafts a name, category, "used for" sentence and count.
3. Tesseract looks for similar items: "You already have a claw hammer. Is this another one?"
4. You correct the draft, choose the place and save.

The confirmation matters because a model can misread a photo, and a wrong count or name would be trusted later. Without a photo describer, you type the name and "used for" sentence yourself and everything else works the same.

## Searching

1. Calculate the vector of the query.
2. Score every record by closeness in meaning.
3. Add a small bonus for matching keywords, ignoring filler words.
4. If a query word appears in no record, correct it to the closest known word using trigrams, and search with that too.
5. Return the best results with their place, count and photo.

**"Do I already own this?"** goes one step further, because ranking always returns something, even when you own nothing similar. When Claude is asking, it receives the closest items and judges for itself. On the web page, an optional language model makes that call. With neither, the page shows "closest things you own" and does not claim a match.

## Technology

| Part | Choice | Why |
|---|---|---|
| Language | Python 3.13 | The best support for running models locally, and an official MCP library |
| Web API | FastAPI | Typed, small, and documents itself |
| Database | SQLite with FTS5 (keywords, trigrams) and [sqlite-vec](https://github.com/asg017/sqlite-vec) (vectors) | One file, no server to run, easy to back up |
| Embeddings | [fastembed](https://pypi.org/project/fastembed/) with a small multilingual model | Runs without a GPU or PyTorch |
| Photo describer | Off, local through Ollama, or Claude | Loaded only when a photo arrives, see below |
| MCP | Official [Python SDK](https://py.sdk.modelcontextprotocol.io/), over HTTP | Served by the same process as the API |
| Packaging | Docker Compose, for x86 and ARM | What most NAS systems support |

**Why not PostgreSQL with pgvector?** It is a good option, and the one to move to if Tesseract ever serves many users. For one household it adds a second service to run, upgrade and back up. sqlite-vec compares the query with every vector, which took about 16 ms for 10,000 records and 160 ms for 100,000 on a 4-core cloud machine. A low-power NAS will be slower, but a personal collection is likely to be nearer the first number. All database code sits behind one module, so the move stays possible.

**sqlite-vec is young** (0.1.9 is the current stable version). We pin its version. Vectors can always be recalculated from the text, so it never holds the only copy of anything.

**Embedding model.** We pick the smallest model that finds the right records, not the one with the best benchmark score. The candidates, smallest first:

| Model | Download in fastembed |
|---|---|
| paraphrase-multilingual-MiniLM-L12-v2 | 0.22 GB |
| Qwen3-Embedding-0.6B, quantized | 1.12 GB |
| EmbeddingGemma-300M | 1.24 GB |

On a [multilingual benchmark](https://arxiv.org/pdf/2509.20354), full-size Qwen3 scores 64.3 and EmbeddingGemma 61.2. The larger two must be clearly better on our own queries to earn their memory. None of the three has been tested on our queries yet, so that test is the first step of the plan.

## Running on a NAS

The reference machine is a home-built NAS with a Ryzen 9 7900X, ZFS storage and about 6 GB of memory to spare. That is a ceiling, not a target.

| Part | When it uses memory | Expected size |
|---|---|---|
| App, database and embedding model | Always | Mostly the embedding model. Goal: under 1 GB in total |
| Local photo describer, if turned on | Only while describing photos, then unloaded | About 4 GB, estimated from the 3.3 GB download of [Qwen3.5 4B](https://ollama.com/library/qwen3.5:4b) |

These are estimates until step 1 of the plan measures them.

- **No GPU is needed.** Describing a photo is the only heavy job. PhotoPrism's documentation reports [10 seconds to over a minute per request without a GPU](https://docs.photoprism.app/user-guide/ai/ollama-models/). It runs in the background, one photo at a time, with a limit on CPU cores, so it does not disturb other services.
- **A GPU can be turned on.** It would make photo descriptions faster and move their memory use to the card, but costs power. Ollama [supports cards as old as the GTX 10 series](https://docs.ollama.com/gpu).
- **The database must be on the NAS's own disks.** SQLite's write-ahead log [does not work over a network share](https://www.sqlite.org/wal.html).
- **Nightly backups** use SQLite's own backup command, because copying a live database file can produce a broken copy.

## Optional cloud services

Every model sits behind one of two small interfaces, `Embedder` and `PhotoDescriber`, chosen in the settings. The default configuration makes no calls to outside services after the models are downloaded.

If you turn on Claude for photos, only the photo and the instruction are sent, never your notes. Anthropic does not offer an embedding model, so cloud embeddings would need another provider. We leave them out until someone needs them.

Data retention differs by model. Claude Opus 5.6 is on Anthropic's list of [models whose inputs are kept for at least 30 days](https://support.claude.com/en/articles/15425695-covered-models). Sonnet 5.6 and Haiku 5.5 are not on that list, and cost less. The settings page should state this next to the choice.

## Claude and other AI apps

The MCP server offers a small set of tools: `search`, `save_note`, `find_items`, `update_item` and `list_locations`. Deleting stays on the web page, where a person confirms it.

- **At home,** Claude Code connects to the NAS address with an access token.
- **From claude.ai or the phone app,** the server [must be reachable from the internet](https://www.claude.com/docs/connectors/building) and should use OAuth sign-in. That needs a tunnel or reverse proxy with HTTPS, so it comes last in the plan.

Search results given to Claude are sent to Anthropic as part of the conversation, even when everything else runs at home. This is unavoidable, so the setup guide must say it clearly.

## Security and privacy

- **No secrets in the repository.** Settings come from environment variables or Docker secrets. An `.env.example` lists the names only, and an automated check for leaked secrets runs on every push.
- **No personal data in the repository.** Tests and examples use invented records. The database, photos and backups are ignored by git.
- **Tesseract is not a password manager.** It checks new notes for private keys, wallet recovery phrases and common API keys, and refuses to save them. It should remember where the secret is kept, not the secret.
- **Every request needs a login or a token,** also on the home network. Tokens are stored hashed, can be revoked, and can be read-only.
- **Data at rest** relies on the NAS's volume encryption, and backups are encrypted before they leave the NAS. Encrypting the database itself would add little, because the key would sit on the same machine.
- **Saved text is data, not instructions.** MCP results are labelled as such, so that a note cannot steer the AI that reads it.

## Code layout

```
src/tesseract/
  core/        Records, saving, searching. Knows nothing about HTTP or SQLite.
  storage/     SQLite database, migrations, photo files
  providers/   Embedders and photo describers, one file each
  api/         REST endpoints
  mcp/         MCP tools
  web/         Web page
tests/
  search_quality/   Invented records and queries, scored on every change
```

Dependencies point inwards: `api`, `mcp`, `storage` and `providers` depend on `core`, never the other way round.

## Plan

1. **Search core.** Notes, the database, the embedding model and a command line. Compare the embedding models in English and Italian, measure their memory use, and keep the smallest that works.
2. **API, login and container.** Running on the NAS with backups.
3. **MCP server at home.** Claude can save and search.
4. **Items.** Places, counts and photos, with the web page.
5. **"Do I already own this?"** Including the optional language model.
6. **Access from outside.** HTTPS and OAuth, for claude.ai and the phone.

## Open questions

- Will other people in the household have their own private notes? The design assumes one user. Adding an owner to each record is cheap now and awkward later.
- Which licence should the public repository use?
