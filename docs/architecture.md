# Architecture

Status: steps 1 to 7 of [the plan](#plan) are built, and step 8 without its language models. Last changed on 23 December 2026.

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

Later tests showed one weakness: when a collection mixes languages, a question tends to find records in its own language first. Search now [corrects for that](#several-languages).

This is a small set, and the same person wrote the records, the context and the questions. Treat the numbers as direction, not as expected accuracy.

## Overview

```mermaid
flowchart LR
  web[Web page and phone camera] --> api[REST API]
  apps[AI apps such as Claude] --> mcp[MCP server]
  api --> core[Core: save, search, items]
  mcp --> core
  core --> db[(SQLite or PostgreSQL)]
  core --> photos[(Photo folder)]
  core --> embed[Embedding models on the NAS]
  core -. optional .-> vision[Photo describer: local or cloud]
```

The REST API and the MCP server are thin. Both call the same core, so a search gives the same answer everywhere. MCP (Model Context Protocol) is the standard that lets AI apps use outside tools.

## Data

| Table | Holds |
|---|---|
| `users` | Accounts |
| `invitations` | Links for new users, and for users who lost their passkeys |
| `sign_ins` | A user's passkeys and linked accounts |
| `sessions` | The browsers that are signed in |
| `access_tokens` | The AI apps that may use a workspace, and save there |
| `access_token_workspaces` | The other workspaces that such an app may use |
| `workspaces` | Separate collections, each with its own records, places and photos |
| `memberships` | Who can use which workspace, as owner, editor or reader |
| `records` | Every note and item: the text or name, its context and dates, and when it was moved to the trash |
| `record_versions` | What a record said before each change |
| `places` | Places inside places, such as a house > storage room > first shelf on the right. A house can have coordinates |
| `stock` | How many of an item are in each place. A record with stock is an item |
| `photos` | The record that a photo belongs to, and whether its upload has finished and it was prepared for search. The photo itself is in a folder |
| `photo_codes` | The QR codes, barcodes and the like that were read from a photo |
| `record_words` | The distinct words of each record, for exact matches |
| `embeddings` | The vector of each text, plus the model and version that made it |
| `photo_embeddings` | The same for each photo, from [another model](#finding-by-photo) |
| `jobs` | Later: work still to do in the background, such as describing a photo, with its attempts and last error |

- **Context** is one optional free-text field on any record. For a tool, the draft says what it is used for. For a note, it can hold a few words you might search with later. It never changes your original text. Once photos can be described, it will be marked as drafted or written by you.
- **Counts are stored per place.** "You have 3" can then become "2 on the first shelf on the right, 1 in the garage". The place may be unknown, and the count may be 0.
- **Each vector records its model,** because vectors of different models cannot be compared.

## Users and workspaces

**Names can change.** Users have unique names, which others type to share a workspace with them. Access, passkeys and AI apps belong to the user's id, so nothing breaks when someone changes their name.

Every user starts with a private workspace. They can create more and invite others, for example to share the tools of a household while keeping their own notes private. A search covers all of a user's workspaces, ranked together, so nobody has to remember where they saved something. New records go to the workspace that is open.

**A record can move** to another workspace if the user can change both. Its photos move along. An item stays in the places with the same names, and places that the other workspace does not have are added, without their coordinates.

Every record, place, photo and vector belongs to exactly one workspace. Core functions only accept a workspace that has already been checked against the user's memberships, so code that forgets the check does not compile. Tests try to read another workspace's data through every endpoint and MCP tool, on both databases.

## Signing in

Tesseract never stores a password. There are two ways to sign in:

- **Passkeys** are the main way. The device confirms who you are with a fingerprint, face or PIN.
- **An OpenID Connect provider,** such as Google, can be turned on by whoever runs the install. Everything works without it.

**Accounts are by invitation.** An administrator adds people in the settings and gets a link for each, which works once and expires after three days. It lets the new user create a passkey or link their provider account. Signing in with a provider account that nobody linked is refused, because otherwise anyone with a Google account could get in. The link is to the provider's permanent account id, not the email address, which can change hands.

**Losing a passkey.** Users can add several passkeys, and the page suggests a second one. If all are lost, an administrator creates a new link. There is no recovery by email, which would need a mail server and would be the weakest way in.

**Administrators** are the first user of an install and those whom the command line promotes. After an upgrade from a version without administrators, it is the oldest account. They can only manage invitations, and see the names of all users but not their workspaces. A new link lets its holder sign in as that person, though, so everyone must be able to trust the administrators. An account that nobody has used can be withdrawn, for example after a typing mistake. AI apps cannot invite anyone.

**Requirements.** Both ways need HTTPS and a fixed domain name, which the install sets as its address. A passkey [only works on the domain it was created for](https://web.dev/articles/webauthn-rp-id), so changing the domain later means that everyone needs a new link. Google [does not accept IP addresses or made-up domain endings](https://support.google.com/cloud/answer/15549257).

Sessions are kept in the database, end after 90 days without use, and can be ended from the settings page. Removing a passkey also ends the sessions that were started with it, so a lost phone is signed out in one step. AI apps use access tokens instead, see [below](#claude-and-other-ai-apps).

## Places

"You have a saw" is not much help if the saw is in another house. So the top level of a place is a house or other site, and it matters in every answer:

> You have one, but not here: it is in the garage of the other house.

When you add a house, you can say that you are there now. From then on, the web page asks the browser for your location when you add an item, and suggests the known house within a kilometre. You then pick the room and shelf, or add new ones. Choosing the house by hand always works too.

**Browsing.** Opening a place shows what is directly inside it, how many items each of those has, and all items in it at any depth. An item added from there is already in that place.

**Labels.** A printed label has the name of a box, shelf or other place, and a QR code that opens it: scan it with the phone's camera to see what is inside or to add something. The code holds only the address of the install and the id of the place, `/places/{id}`. So it keeps working when the place is renamed or moved, and tells a stranger nothing, because the page asks them to sign in and then says that there is no such place. It stops working if the install changes its address. Labels are made in the browser, for common label sheets or plain paper.

A place can be renamed, or moved with everything in it, such as a toolbox that goes to another room. It can only be removed when it is empty.

**Why the browser and not the photo?** Phones often remove the location from a photo before a web page receives it. Android's [photo picker strips it](https://www.androidauthority.com/android-photo-picker-location-3683074/), and iPhones leave it out unless you [choose to include it](https://bugs.webkit.org/show_bug.cgi?id=257534) when picking the photo. If a photo does contain a location, Tesseract suggests the house at that location instead.

**This needs HTTPS.** Browsers [only share a location with a secure page](https://developer.chrome.com/blog/geolocation-on-secure-contexts-only). Without it, you choose the house by hand.

**Coordinates are private.** They are rounded to about 100 metres and stay in the database: the API only says whether a place has them, and MCP results only give its name. The original photo keeps its location in the photo folder. The copies that people see have none, and neither will one that is sent to a cloud service.

## Saving

**A note** is stored and searchable at once: text in, vector calculated, done.

**An item from a photo** takes a confirmation step:

1. You upload the photo, and the page suggests the house.
2. Later: the photo describer drafts a name, context and count.
3. Below the name, the page shows the closest things you own, with the house and count.
4. If one is the same, you add the new ones to it. If not, you choose the place and save a new item.

**Adding to an item** raises the count in the place you chose. If you only said the house, or nothing, and the item is in just one place there, that place is meant. A place in another house is never assumed: it becomes a second place of the same item. You see and can correct the result before it is saved.

The confirmation matters because a model can misread a photo, and a wrong count or name would be trusted later. Without a photo describer, you type the name and context yourself and everything else works the same.

**A photo** is kept exactly as it was uploaded, next to two smaller copies for the page, which are upright and contain nothing but the picture. JPEG, PNG and WebP work, up to 40 MB. A photo that belongs to no record is deleted a week after its upload, so a photo that you remove may stay on the disk until then.

**New information about a saved note** should change that note, because search could otherwise show the outdated one first. While you write, the page shows the closest notes. "Update this note" opens one next to your new text. Nothing is merged by itself: Tesseract can tell that two notes are similar, but not which one is right.

**Earlier versions** make every change safe, also one by an AI app. When the text, context or stock changes, the record keeps what it said before, with the date.

- Restoring a version is a change too, so nothing gets lost by it.
- Search never finds versions.
- They belong to the record: they move to another workspace with it, stay with it in the trash, and are deleted with it for good.
- They hold no photos. Restoring one leaves the photos as they are.
- A version knows the names of its places. A place that was removed since is added again when the version is restored.

## Codes in photos

A photo of a label is enough to find the item by its serial number later. QR codes, barcodes, Data Matrix, PDF417 and Aztec codes are read from every photo in the background, shortly after it arrives, and so are printed serial numbers. Photos from before this feature are read after the upgrade.

- **What was read stays apart** from what the person wrote. It belongs to the photo, so it goes with it when the photo is removed or the item moves. The page of the item lists it, and a code that a person removes does not come back.
- **Codes that give access are not kept,** because nobody can see what a code contains. This covers Wi-Fi passwords, sign-in codes, addresses with a password or token, setup codes of smart home devices, and what the [check for secrets](#security-and-privacy) finds in a note. Neither are codes that only contain bytes, or more than 500 characters. The photo itself still shows them.
- **Of printed text, only what is labelled as a serial number is kept,** such as after "S/N" or "Matricola", because a sticker on a router also shows its password. A number without such a label is not found.
- **Tesseract's own labels are left out,** because the label on a box says where something is, not what it is.
- **A crash is not repeated forever.** Each attempt is counted before it starts, and a photo is given up after three.

We compared two libraries on 22 everyday photos with small, bent and crowded codes. [zxing-cpp](https://github.com/zxing-cpp/zxing-cpp) read them in 0.8 seconds without a mistake. [rxing](https://github.com/rxing-core/rxing), which is written in Rust, found about as many but took 9 seconds and read two codes that were not there. zxing-cpp is C++, so it only gets the pixels, which Rust code has decoded.

Printed text is read with [PP-OCRv6](https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx), two small models of 23 MB together under the Apache 2.0 licence. They run on the CPU in the same ONNX Runtime as the embedding model and are only in memory while a photo is read. Most photos took under a second, and a page full of text 8 seconds. On 52 photos of type plates, many of them worn or engraved, the right number was picked for 30, and for 9 a wrong one, mostly with a character misread or missing. Searching by a part therefore often still works, and the similar characters O and 0, or I, L and 1, count as the same.

## Finding by photo

If `TESSERACT_PHOTO_SEARCH=true` is set, a photo is enough to find an item by how it looks, such as "blue toolbox with a yellow handle", also if its text says little. For this, [EmbeddingGemma 2](https://huggingface.co/onnx-community/embeddinggemma-2-ONNX) turns photos and questions into vectors that are close together if the photo shows what the question asks for. It writes no description, so there is nothing to correct.

**Why a second model.** The model for texts cannot see photos, and this one is worse with questions about notes. We tried it with 171 everyday photos and 356 searches in English and Italian, together with 140 notes and items without a photo:

| Right record first | Looks, with a vague text (150) | Notes, in other words (160) |
|---|---|---|
| Texts only | 0 | 111 |
| **Second model for photos** | **116** | **108** |
| The new model for everything | Not measured | About 75 |

The whole program, with 40 of these photos, found the right item first for 63 of 80 such searches, and none before. It answered as many questions about notes as without photos.

- **Photos only add to the score.** One that clearly shows what was asked for counts about as much as a good match in the text. One that hardly fits adds nothing, and only the best photo of a record counts.
- **What a thing is for** is harder to see. From the photo alone, "make holes in the wall" found the right kind of thing first for about a third of the searches, so a name still helps.
- **"Do I already own this?"** and similar notes only compare texts.
- **Photos are prepared in the background,** a few at a time and newest first, also those from before this feature. Each takes about 8 seconds on two cores of a cloud machine. Until then, the text finds the record as before.
- **It is off by default,** because it needs about 420 MB more memory. Until it is turned on, nothing is downloaded, loaded or calculated. Turning it off again keeps the vectors, so turning it on later only prepares what is new.
- **If the model fails,** search answers from the texts.

The 4-bit version found about as much as the uncompressed one. SigLIP 2, the best alternative, was about as good, but only uncompressed and with more than three times the extra memory.

## Deleting

**A deleted note or item goes to the trash** with its photos, and can be restored for 30 days. After that, the server deletes it for good within an hour. Anyone who can change records in the workspace sees its trash, and can also delete something at once.

For everything else, a record in the trash does not exist: searches, lists, places and AI apps leave it out. It also does not keep a place from being removed. If that happens, the place of the restored item is unknown, and its count stays.

Photos of a record that is gone for good are deleted like other unused ones. The daily backups still contain what was deleted until they are replaced.

## Moving data

There are two ways, because they have different purposes:

| | Export and import, on the web page | Copying the install, on the machine |
|---|---|---|
| Who | Anyone, for the workspaces they can see | Whoever runs the install |
| What | Notes, items, places, photos, codes and earlier versions | Everything, also people, passkeys, sessions and connected apps |
| How | A ZIP file in [an open format](export-format.md) | Copying the data folder, or `tesseract copy-to-postgres` to change the database |

So a file that someone downloads never contains what lets anyone sign in, and nobody needs a file format for an exact copy.

**Exporting.** The server prepares the file in the background, and keeps it for a week or until the next one.

- The photos in it are links to the same files, so it needs almost no space on the disk.
- Nothing is compressed, because photos hardly get smaller. The position of every byte is therefore known, so an interrupted download can continue anywhere, also after a restart.
- Owners of a workspace get the original photos and the coordinates of places. Others get what the page shows them: copies without a location.
- The trash is left out. Restore what you want to keep.
- Every request for the file checks again that the person can still see all of its workspaces.

**Importing.** The person chooses for each workspace in the file whether it goes to one they can change, to a new one, or nowhere.

- The whole file is checked before anything changes. Someone else may have made it, so it gets the same checks as typed text, and limits on how much it can unpack to. The page lists the notes that cannot be imported.
- Nothing is overwritten. What the person already has, also in the trash or in another workspace, is not added again. This makes it safe to import a file twice, or to continue after a failure.
- Records and places keep their ids, so printed labels still work. If a record with the same id belongs to someone else, the copy gets a new id, which is the same with every import.
- Places are matched by id, then by name.
- Vectors are not in the file, but calculated again, also those of photos.

**Changing to PostgreSQL** copies every table in one transaction, so the new database has everything or nothing. The command refuses a database that already has users.

## Searching

1. Calculate the vector of the question, and [correct it for the language](#several-languages).
2. Score every record in all of your workspaces by closeness in meaning, or in only one if you choose it.
3. Add a small bonus for matching words, ignoring case, accents and filler words. Rare words, such as a brand or serial number, count more.
4. Add a larger bonus to items if the names of their places match. The vectors leave places out, so renaming or moving a place takes effect at once. In our tests this found the right item for 10 of 11 questions about a place, and changed nothing for the others.
5. Put items first if the question contains a [code from their photos](#codes-in-photos), or at least six characters of it with a digit. Spaces and dashes do not matter. Shorter parts, which can also be a year or a size, count like a matching word, unless they are the whole question.
6. If search by photo is on, add a bonus if a photo [shows what was asked for](#finding-by-photo). This runs next to the first two steps.
7. Return the best results with their place, count and photo.

**"Did I write this down before?"** compares the text of a new note with the notes in all of your workspaces, leaving out items. In our test, the note about the same thing came first for all 28 new notes, in English and Italian. It scored 0.42 or more, so notes below 0.35 are not shown. For 10 of 12 new notes about something else, that left nothing to show.

**"Do I already own this?"** compares the name of a new item with the items in all of your workspaces, leaving out notes and the names of places. Among 23 test items, it put the right one first for 17 of 18 names in the same or other words. Across languages it is weaker: for 15 Italian names of mostly English items, the right one was among the first three 12 times.

Ranking always returns something, even when you own nothing similar, so somebody has to judge the closest items:

| Where you ask | Who judges | |
|---|---|---|
| AI apps, over MCP | The app's own model | Built |
| Web page | You: it shows "closest things you own" and claims nothing | Built |
| Web page, with a language model set up | The local or cloud model from the settings | Later |
| Web page in desktop Chrome | Optionally, Chrome's built-in model | Later |

Chrome's [built-in Gemini Nano](https://developer.chrome.com/docs/ai/prompt-api) is free and keeps the data on the computer. It is an extra, not something to rely on: it needs desktop Chrome 148 or later and 22 GB of free disk, does not run on phones, and does not list Italian among its languages.

### Several languages

Part of a vector only says which language a text is in, so a question used to find records in its own language first. Search now takes half of that part out of the question's vector. This needs no second model, no new vectors and no measurable time.

We measured it with 70 Italian and 70 English records on the same subjects, and 160 questions in other words:

| Right record first | Before | Now | If all of it is taken out |
|---|---|---|---|
| Question in the other language (80) | 42 | 53 | 58 |
| Question in the same language (80) | 64 | 63 | 58 |

Half is a compromise, because taking out everything costs answers within one language. We also tried six models that sort the best 20 results again. On top of the correction they found hardly anything more, and each needed about 430 MB or more of memory. Larger embedding models answered fewer of these questions.

It covers English, Italian, German, Spanish and French. German, Spanish and French had less of the problem and barely change: from one fewer to two more of 80 questions across languages, and at most one fewer within a language. Other languages are not corrected, and we have not tested them.

- **To add a language,** translate the sentences in `crates/models/languages.toml` into it and run the test `languages` as described at its top. It calculates how the vectors of each language differ, and writes that into a file next to the model.
- **A new model** needs its own file from the same test. Without one, nothing is corrected, which is right for a model that the correction does not help.

## Technology

| Part | Choice | Why |
|---|---|---|
| Language | Rust | Compiled, light on memory, and strict about mistakes |
| Database access | [sqlx](https://github.com/launchbadge/sqlx) | One library for SQLite and PostgreSQL |
| Vectors in SQLite | [sqlite-vec](https://github.com/asg017/sqlite-vec) | One file, no server to run |
| Vectors in PostgreSQL | [pgvector](https://github.com/pgvector/pgvector) | For people who already run it, or want many users |
| Embeddings | EmbeddingGemma, 4-bit, on [ONNX Runtime](https://github.com/microsoft/onnxruntime) | Runs inside the program, without a GPU |
| Finding by photo | Off, or EmbeddingGemma 2, 4-bit, on ONNX Runtime | [One model for photos and questions](#finding-by-photo) in many languages |
| Photo describer | Off, local through Ollama, or Claude | Loaded only when a photo arrives |
| Photos | [image](https://github.com/image-rs/image) and [kamadak-exif](https://github.com/kamadak/exif-rs) | Decode photos in Rust, which is safer with files from outside than a C library |
| Codes in photos | [zxing-cpp](https://github.com/zxing-cpp/zxing-cpp) | [Faster and more reliable](#codes-in-photos) than what exists in Rust |
| Printed serial numbers | [PP-OCRv6](https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx), tiny and small | [Small enough for the CPU](#codes-in-photos), and no language model |
| API | [axum](https://github.com/tokio-rs/axum) | Widely used and small |
| Sign-in | [webauthn-rs](https://github.com/kanidm/webauthn-rs) for passkeys, [openidconnect](https://github.com/ramosbugs/openidconnect-rs) for providers | Security code we should not write ourselves |
| API description | [utoipa](https://github.com/juhaku/utoipa) | Generated from the code, so that the web page can rely on it |
| MCP | [rmcp](https://github.com/modelcontextprotocol/rust-sdk), the official Rust library | Served by the same program as the API |
| Web page | Vue, TypeScript and Tailwind CSS, built with Vite | See [Web page](#web-page) |
| Packaging | An image for x86 and ARM on GitHub, run with Docker Compose | What most NAS systems support, and upgrading only means downloading the next image |

**Two databases, one behaviour.** Both databases run the same queries and pass the same tests. Only the connection, a few types and the distance function differ. Splitting text into words and ranking happen in the core, so both give the same order. `tesseract copy-to-postgres` [moves an install](#moving-data) from one to the other.

**Speed.** Both databases compare the question with every vector of the workspaces that are searched. This took sqlite-vec 16 ms for 10,000 records and 160 ms for 100,000, using vectors a third larger than ours on a 4-core cloud machine.

**Young parts.** sqlite-vec is at 0.1.9, and the library that connects Rust to ONNX Runtime (`ort`) is still a release candidate. We pin both versions. Vectors can always be recalculated from the text, so neither holds the only copy of anything.

**Model licences.** EmbeddingGemma 2 is under the Apache 2.0 licence. The model for texts, EmbeddingGemma, comes under Google's [Gemma terms](https://ai.google.dev/gemma/terms), not a standard open-source licence. Tesseract downloads a fixed version of each when it is first needed, checks it against a known checksum, and does not include it in the repository.

## Changing the embedding model

The model for texts is one setting for the whole install, `TESSERACT_SEARCH_MODEL`, so that only one has to stay in memory:

| Model | Right record first, English in other words (18) | Memory of the server | Time per search |
|---|---|---|---|
| `embeddinggemma-300m-q4`, the default | 14 | 0.3 GB | 69 ms |
| `embeddinggemma-300m-q8` | 17 | 1.5 GB | 251 ms |

Everything else in the search quality test differed by one answer at most. Time is on two cores of a cloud machine, with everything around the model.

Changing it means a new vector for every record, because vectors of different models cannot be compared. The texts are not touched. The server does this in the background when it starts with another setting, or with a version that has another default:

1. It calculates the new vectors. Search keeps using the old model in the meantime, and new or edited records get a vector of the old model first.
2. When every record has a new vector, search switches over. Searches and saves that still use the old model are finished first.
3. The old vectors are deleted, and the old model leaves the memory.

**Which model is in use** is not stored anywhere: it is the one with the most vectors. So the change can be interrupted at any time and continues with the next start, and setting the old model again undoes it. If the new model cannot be downloaded or fails, search stays with the old one, and the server tries again every ten minutes.

It takes about 40 ms per short record on one core with the default model, so around 7 minutes for 10,000, and about four times as long with the larger one. During the change both models are in memory. Without a server, `tesseract reindex` does the same.

**To add a model,** describe it in `crates/models/src/search_model.rs` with its own [language correction](#several-languages) and lowest score for similar notes, and add it to the search quality test. It has to pass before we offer it. A model that installs may still use must stay in the list, because search needs it until the change is complete.

## Recovering from failures

A lost connection or a restart should cost time, not data, and nobody should have to notice.

**One rule for retries.** Storage reports whether a failure is temporary, such as a lost connection, or permanent. Background work repeats a temporary failure with growing pauses for about two minutes. A person waiting for an answer gets an error quickly instead, and the web page offers to try again.

| What fails | What happens | |
|---|---|---|
| The database restarts during background work | The step is repeated until the database is back | Built |
| The database server starts later than Tesseract | Tesseract waits for it | Built |
| Tesseract stops during a model change | Search uses the old model again, and the change continues with the records that are left | Built |
| The new model cannot be downloaded | Search stays with the old one. The download is tried again every ten minutes | Built |
| A backup fails or is interrupted | It is tried again after ten minutes. An incomplete copy never replaces a good one | Built |
| A record is edited while its new vector is calculated | The outdated vector is dropped and calculated again | Built |
| The model download breaks off | It continues where it stopped, and the file is used only if its checksum is right | Built |
| The phone changes network while saving or searching | The page repeats the request for about 15 seconds | Built |
| The answer to a save gets lost | The app chooses the record's id, so sending the save again does not add a second record. For AI apps, the id follows from the text | Built |
| The person is signed out when they share something from another app | The phone keeps it. After signing in, they continue where they were | Built |
| There is no connection while saving | The device keeps it and [sends it later](#without-a-connection) | Built |
| Tesseract restarts while an AI app is connected | The app just continues, because no request depends on an earlier one | Built |
| The answer to an app's token refresh gets lost | The app repeats the request and gets the same tokens | Built |
| Someone deletes the wrong thing | It can be restored for 30 days | Built |
| Tesseract stops while it deletes old trash or unused photos | The next run, within an hour, continues | Built |
| Tesseract stops while it reads the codes in photos, or prepares them for search | The next start continues with the photos that are left | Built |
| The model for photos cannot be downloaded or fails | Search answers from the texts, and preparing the photos is tried again every ten minutes | Built |
| Tesseract stops during a job | Jobs are rows in the database. A job left unfinished is picked up again | Step 8 |
| A job keeps failing | It is tried again later, a few times over some hours. Then it is marked as failed, with the reason and a button to try again. Other jobs carry on | Step 8 |
| A cloud service is slow or down | Every call has a time limit, and the job is tried again later. Saving never waits for it | Step 8 |
| The phone changes network during an upload | The photo is sent in parts of 512 KB. The page asks how much arrived and sends the rest. A checksum confirms that the photo is complete | Built |
| The download of an export breaks off | The browser continues it where it stopped | Built |
| The upload of an import breaks off | It is sent in parts and continues by itself. If the page was closed, choosing the same file continues it | Built |
| Tesseract stops during an export or import | The next start continues. A failure in between is tried again after a minute, and if it stays, the page says how much was imported | Built |

Jobs may run twice, for example when Tesseract stops just before marking one as done, so each must be safe to repeat.

## Web page

- **Simple.** The search box comes first, and saving is one step away. It works well on a phone, and the design stays minimal.
- **Forgiving.** Text you typed is kept in the browser until the server confirms it, so a lost connection or a closed page does not lose a note. A photo is only safe once it has arrived, so closing the page during an upload means choosing it again, unless it was shared from another app or there was no connection. Requests that fail for a moment are repeated. Signing out deletes what was not saved.
- **Installable.** Phones can add the page to the home screen. On Android, the installed app receives text and photos from other apps. A [service worker](https://developer.mozilla.org/en-US/docs/Web/API/Service_Worker_API) puts them into the browser's storage before the page opens, and they stay there until they are saved or discarded. iPhones [cannot share into web apps](https://bugs.webkit.org/show_bug.cgi?id=194593).
- **Works without a connection.** See [below](#without-a-connection).
- **Never outdated.** The page always comes from the server. A stored copy opens only when the server does not answer within three seconds. An app that stays open looks for a new version whenever someone returns to it, and changes to it when they go to another page.
- **Small components.** Each has one job. Calls to the API and shared state live outside them, in their own modules.
- **Tests where something can break.** Components are tested by what a user sees and does. Plain markup gets no test.
- **Part of the program.** The built files are included in the Rust program, so there is still one container to run. The page loads nothing from other websites, and the browser is told to refuse it.

### Without a connection

In a cellar or storage room, a phone often has no signal. People can still search, browse places, look at notes and items, and save. It also covers a server that is restarting, and a signal that leads nowhere: if a request takes longer than usual, the page asks whether the server answers at all, and gives up after three seconds.

**The copy.** Each device keeps the notes, items, places and small photos of all workspaces that the person can see. It asks for a list of what was last changed when, and downloads only what is new. It does so when the page opens, when someone returns to it, after each change, and when the connection is back. The codes from photos are not in the copy.

**Searching** compares words, because the embedding model is too large for a phone. Rare words count more, and incomplete words and typos also match. "Hammer" finds the hammer, but "something to smash nuts" does not, unless its context says so. The page says that these are only matching words.

**Saving** keeps a new note or item, a change to one, a new place and photos on the device, marked as "not sent yet". Everything else, such as deleting or moving, waits for a connection while the page stays open.

- What is waiting is sent in order: first places, then notes and items with their photos. The ids are chosen on the device, so nothing is saved twice.
- In browsers based on Chromium, the service worker also sends it when the page is closed. Others send it when Tesseract is opened again.
- If the same note was changed somewhere else in the meantime, both changes are combined. If they changed the same field, the person decides, and sees both.
- If the server refuses something, such as a password, the start page shows it with the reason until it is corrected or discarded.

**Losing the device.** Ending its session from another device deletes the copy as soon as the page is opened with a connection. Without one, the copy stays readable to whoever can unlock the device. Signing out deletes the copy and what is waiting, after a warning.

## Running on a NAS

The reference machine is a home-built NAS with about 6 GB of memory to spare. That is a ceiling, not a target.

| Part | When it uses memory | Size |
|---|---|---|
| Command line, with the embedding model | Once a question or note needs the model | 244 MB at its peak, measured |
| Server | Always | 265 MB, measured. The longest possible note needs about 100 MB more for a moment, and reading a photo with 50 megapixels about 330 MB |
| Search by photo, if turned on | Once there are photos | About 420 MB more, and for a moment up to 500 MB on top while a photo is prepared, measured |
| Local photo describer, if turned on | Only while describing photos, then unloaded | About 4 GB, estimated from the 3.3 GB download of [Qwen3.5 4B](https://ollama.com/library/qwen3.5:4b) |

- **Describing a photo is the only heavy job.** Without a GPU it can take [10 seconds to over a minute](https://docs.photoprism.app/user-guide/ai/ollama-models/) for each photo. It runs in the background, one photo at a time, with a limit on CPU cores, so it does not disturb other services.
- **A GPU can be turned on.** It would make photo descriptions faster and move their memory use to the card, but costs power. Ollama [supports cards as old as the GTX 10 series](https://docs.ollama.com/gpu).
- **An SQLite database must be on the NAS's own disks.** Its write-ahead log [does not work over a network share](https://www.sqlite.org/wal.html).
- **Long notes take longer to save.** A short one takes about 50 ms, one of the maximum length up to 10 seconds on two cores of a cloud machine. Searches wait in the meantime.
- **Daily backups** are made by the server, which keeps the newest 14. They use the database's own backup command, because copying a live database file can produce a broken copy. This covers SQLite. PostgreSQL has its own tools, and whoever runs it usually has a routine for them. Photos are not included either: their files never change, so any backup tool can copy them while Tesseract runs.
- **A copy before every database update.** A new version updates the tables when it starts. It first copies an SQLite database, and stops if it cannot, so there is always a way back to the version before.
- **The container has few rights.** It runs without root and can only write to its data and backup folders.

## Optional cloud services

Models sit behind small interfaces, `Embedder`, `PhotoDescriber` and `Judge`, chosen in the settings. The default configuration makes no calls to outside services after its models are downloaded. ONNX Runtime would report its use to Microsoft by default, so Tesseract switches that off.

If you turn on Claude for photos, only the photo and the instruction are sent, never your notes. If you also turn it on for "do I already own this?", the closest items are sent too. Anthropic [does not offer an embedding model](https://platform.claude.com/docs/en/build-with-claude/embeddings), so cloud embeddings would need another provider. We leave them out until someone needs them.

Data retention differs by model. Claude Opus 5.6 is on Anthropic's list of [models whose inputs are kept for at least 30 days](https://support.claude.com/en/articles/15425695-covered-models). Sonnet 5.6 and Haiku 5.5 are not on that list, and cost less. The settings page should state this next to the choice.

## AI apps

The MCP server offers a small set of tools: `search`, `similar_items`, `save_note`, `save_item`, `update_text`, `update_stock`, `delete`, `list_deleted`, `restore_deleted`, `list_versions`, `restore_version`, `move_to_workspace`, `view_photo` and `list_places`. An app names a place by its path, such as house, room and shelf, and what does not exist yet is added. Deleting something for good stays on the web page.

**Updating instead of duplicating.** `save_note` first looks for notes that may be about the same thing. If there are any, it saves nothing and returns them. The app then either changes one with `update_text`, or repeats the call and says that the note is a new one. The server does this check itself, because not every model would think of it. `update_text` returns what the text said before, so the app can tell the person what changed. The earlier version is kept, as with every change.

**Everything an app does can be undone,** by the person and by the app itself. What it deletes goes to the trash, and what it changes stays as an earlier version. Only moving is different: whoever is in the other workspace may have seen the note before it moves back.

**New tools after an upgrade.** Tesseract tells apps not to keep its list of tools, but some do, claude.ai [for hours](https://github.com/anthropics/claude-ai-mcp/issues/45). They ignore every way in which a server can announce a change. The instructions of the server therefore name what it can do, so that an app with an old list can say that instead of claiming that Tesseract cannot do it.

**Photos** are sent one at a time, as copies of at most 110 KB, because apps limit how long an answer may be. They are made from the copies that the web page shows, which contain no location.

**Any model.** The tools use only what the standard has had for long: no sessions, and results as text next to the structured form. The descriptions of the tools explain everything that a model needs, because some apps ignore the instructions of the server. Their parameters leave out what some models reject, such as references and `null`.

An app acts for one user. The person chooses which workspaces it may use, and all of theirs are chosen at first. A workspace that they join later is not added by itself. An app searches all it may use, and saves in one that the person picked unless they tell it another. Every result says which workspace it is from. An app never may do more than its user. The person also chooses whether it can save, change texts, delete and restore, move things between workspaces and see photos, and can change that later. The settings page lists the apps, shows when each was last used, and removes them. When a new version adds a right, apps that are already connected do not get it by themselves.

**Apps ask for access with OAuth.** claude.ai, for example, [needs it](https://claude.com/docs/connectors/building/authentication) for most accounts. Here Tesseract itself grants the access, which is separate from signing in with a provider.

- **Tesseract keeps no list of apps.** An app's id is the address of a document in which it describes itself. Tesseract fetches it, only from public addresses, and accepts only the return addresses it lists. Some apps, such as Gemini and Mistral, still need the older way, in which an app registers itself. The id that they get contains the whole description, so strangers cannot fill a table.
- **The person sees the website behind the app,** because an app can call itself anything. For an app that registered, this is the website that gets the access. There is a warning if the access goes to another website, or to a program on the computer.
- **Access tokens work for an hour.** The app then exchanges its refresh token for a new pair. If a used refresh token comes back although the app already had the new pair, someone may have stolen it, so the connection ends.

**Access tokens that a person creates** are for apps that cannot sign in. They have no end date.

Apps on the web and on phones connect from their company's servers. For claude.ai, for example, the server [must be reachable from the internet](https://claude.com/docs/connectors/building/authentication).

What an app finds is sent to the company that runs it as part of the conversation, even when everything else runs at home. This is unavoidable, so the settings page and the setup guide say it.

## Security and privacy

- **No secrets in the repository.** Settings come from environment variables or Docker secrets. An `.env.example` lists the names only, and an automated check for leaked secrets runs on every push.
- **No personal data in the repository.** Tests and examples use invented records. The database, photos and backups are ignored by git.
- **Tesseract is not a password manager.** It checks new notes for private keys, recovery phrases and common API keys, and refuses to save them. It should remember where the secret is kept, not the secret.
- **Every request needs a session or a token,** also on the home network. Tokens are stored hashed, can be revoked, and can be read-only.
- **The command line is for whoever runs the install.** It works directly on the database and can act as any user, so access to the data folder must stay limited.
- **Data at rest** relies on the NAS's volume encryption, and backups are encrypted before they leave the NAS. Encrypting the database itself would add little, because the key would sit on the same machine.
- **Saved text is data, not instructions.** MCP results are labelled as such, so that an AI is less likely to follow instructions hidden in a note.

## Code layout

```
crates/
  core/        Records, places, workspaces, saving, searching. No HTTP, no SQL.
  storage/     SQLite and PostgreSQL
  models/      Embedding models and label reader, later photo describers and judge
  photos/      The photo folder, and the smaller copies
  transfer/    Exporting to a file and importing it
  server/      REST API, sign-in and MCP server
  cli/         The program: runs the server, or works from the command line
  testing/     Lets the same tests run on both databases
web/           Web page
tests/
  search_quality/   Invented records and questions, scored on every change
```

[api.md](api.md) describes the REST API, [export-format.md](export-format.md) the exported file, and [web/README.md](../web/README.md) the code of the web page.

`core` defines the interfaces, and the other crates implement or use them. `core` never depends on the others.

## Plan

1. ~~**Search core.** Users, workspaces, notes and search on SQLite, with a command line.~~
2. ~~**PostgreSQL.** The same tests pass on both databases.~~
3. ~~**API, sign-in and container.** Running on the NAS with backups.~~
4. ~~**Web page.** Notes and search.~~
5. ~~**MCP server at home.** AI apps can save and search.~~
6. ~~**Access from outside.** OAuth, for claude.ai and the phone.~~
7. ~~**Items.** Places, counts and photos, with location suggestions.~~
8. **"Do I already own this?"** ~~Similar items while saving~~, and the optional language models, which also describe photos in background jobs.
