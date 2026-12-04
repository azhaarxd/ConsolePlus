# Console+ marketplace

Console+ lists themes and plugins from catalogs: `index.json` files on the web. This folder is the
default catalog, served from this repository's main branch:

```
https://raw.githubusercontent.com/azhaarxd/ConsolePlus/main/marketplace/index.json
```

People can add other catalogs in Settings > Themes and Plugins > Catalogs, so anyone can run one.

| Path | What it is |
| --- | --- |
| `packages/<id>/` | Packages kept in this repository (the examples live here). |
| `listings/<id>.json` | Packages hosted elsewhere ([listings/README.md](listings/README.md)). |
| `dist/` | The zips built from `packages/`. Don't edit them. |
| `index.json` | The catalog. Don't edit it: it's built. |
| `sdk/` | The bridge script and types for screens and widgets. |
| `schema/` | JSON Schemas for `theme.json`, `plugin.json` and `index.json`. |
| `tools/` | `validate.mjs` and `build-index.mjs` (Node 22 or later, no dependencies). |

## Submitting a package

1. Make it: [docs/THEMES.md](../docs/THEMES.md) or [docs/PLUGINS.md](../docs/PLUGINS.md).
2. Either add the folder as `packages/<id>/`, or host the zip yourself and add a listing.
3. Run `node marketplace/tools/validate.mjs`, then `node marketplace/tools/build-index.mjs`, and
   commit the changes to `dist/` and `index.json` with your package.
4. Open a pull request. CI repeats the checks and, for listings, downloads the zip to make sure it
   matches its hash and its listing.

Every version must have a new version number; a published zip never changes. Reviewers read the
code of anything that runs (screens and widgets) before merging.

## How Console+ uses a catalog

- It reads each catalog over https (at most 2 MB) and skips entries it can't use, saying how
  many and why.
- Installing downloads the zip (https only, at most 20 MB), checks its SHA-256 against the
  catalog, then checks the package the same way `validate.mjs` does: safe paths only, no links,
  known file types, size limits, a valid manifest whose kind, id and version match the entry.
  The new version replaces the old one in one step, so a failed update leaves the old one
  working.
- Before a plugin is turned on, or a theme with screens is used, people are told that it runs
  sandboxed pages and which hosts it can reach.
