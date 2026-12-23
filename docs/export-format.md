# Export format

An export is a ZIP file that other programs can read and write. This describes version 1.

```
README.txt       Says what this is, for whoever finds the file
tesseract.json   The workspaces and their places
records.jsonl    The notes and items, one JSON object in each line
photos/          The photos
```

Text is UTF-8, ids are UUIDs, and times look like `2026-12-23T17:30:00Z`. The file is not encrypted.

## tesseract.json

```json
{
  "format": "tesseract-export",
  "version": 1,
  "exported_at": "2026-12-23T17:30:00Z",
  "workspaces": [
    {
      "id": "019b4c5e-7a10-7000-8000-000000000001",
      "name": "Personal",
      "places": [
        {
          "id": "019b4c5e-7a10-7000-8000-000000000002",
          "parent_id": null,
          "name": "House",
          "location": { "latitude": 10.0, "longitude": 20.0 }
        }
      ]
    }
  ]
}
```

A place is inside the one in `parent_id`, or outermost. Only an outermost one can have a location, otherwise `location` is null.

## records.jsonl

One of its lines, spread out here:

```json
{
  "id": "019b4c5e-7a10-7000-8000-000000000003",
  "workspace_id": "019b4c5e-7a10-7000-8000-000000000001",
  "text": "Claw hammer",
  "context": "Breaks hard things",
  "stock": [
    { "count": 2, "place": { "id": "019b4c5e-7a10-7000-8000-000000000002", "path": ["House"] } }
  ],
  "photos": [
    {
      "id": "019b4c5e-7a10-7000-8000-000000000004",
      "file": "photos/019b4c5e-7a10-7000-8000-000000000004.jpg",
      "codes": [{ "format": "EAN-13", "text": "4006381333931" }]
    }
  ],
  "created_at": "2026-12-22T10:00:00Z",
  "updated_at": "2026-12-23T10:00:00Z",
  "versions": [
    { "text": "Hammer", "context": null, "stock": [], "saved_at": "2026-12-22T10:00:00Z" }
  ]
}
```

- **`context`** is null if there is none.
- **`stock`** makes the record an item. `place` is null if the place is unknown. `path` has the names from the outermost place inwards, for people and other programs. An import goes by the id.
- **`photos`** are in the order in which they are shown. The files are JPEG, PNG or WebP. `codes` is null if the photo was not read yet.
- **`versions`** say what the record was before each change, newest first. `saved_at` is when that text was saved. A version may name places that no longer exist.

## Writing a file for Tesseract

- `context`, `stock`, `photos`, `versions` and `places` can be left out.
- Entries may be stored or compressed with Deflate, but not encrypted.
- A photo can be up to 40 MB, and a text as long as one that is typed.
- Use the same ids again when you write the same things again, so that importing both files adds them once.
- Tesseract ignores fields that it does not know. It refuses a file with a higher `version`.
