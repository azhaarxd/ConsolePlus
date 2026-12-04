# Listings

A listing puts a package hosted somewhere else (your own GitHub release, for example) into this
catalog. Add `<id>.json` here with one catalog entry (schema/catalog.schema.json, `$defs.entry`):

```json
{
  "id": "my-theme",
  "kind": "theme",
  "name": "My Theme",
  "version": "1.0.0",
  "author": "You",
  "description": "What it looks like.",
  "download": "https://github.com/you/my-theme/releases/download/v1.0.0/my-theme-1.0.0.zip",
  "sha256": "<sha256sum of the zip>",
  "size": 123456,
  "screenshots": ["https://github.com/you/my-theme/raw/main/screenshot.png"],
  "permissions": { "network": [] },
  "runsCode": false
}
```

CI downloads it, checks the hash and the package, and makes sure `runsCode` and the network
permissions match the package. A new version needs a new download address, so a published
version never changes.
