#!/usr/bin/env node
// Builds the marketplace: each folder in marketplace/packages is checked and packed into
// marketplace/dist/<id>-<version>.zip (the same bytes every time), and marketplace/index.json
// lists them with each listing in marketplace/listings (packages hosted elsewhere).
//
//   node marketplace/tools/build-index.mjs            write dist/ and index.json
//   node marketplace/tools/build-index.mjs --check    fail if they're out of date (CI)
//   ... --verify                                      also download each listing and check it
//
// MARKETPLACE_BASE sets where dist/ is served from (default: this repository's main branch).
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { API, checkPackage, entryProblems, readFolder, readZip, runsCode, sha256, version, writeZip } from "./lib.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const market = join(here, "..");
const base = (process.env.MARKETPLACE_BASE ?? "https://raw.githubusercontent.com/azhaarxd/ConsolePlus/main/marketplace").replace(/\/$/, "");
const check = process.argv.includes("--check");
const verify = process.argv.includes("--verify");
const problems = [];

const entries = [];
const zips = new Map();
const packages = join(market, "packages");
for (const name of existsSync(packages) ? readdirSync(packages).sort() : []) {
  const files = readFolder(join(packages, name));
  const { kind, manifest, errors } = checkPackage(files);
  if (errors.length) {
    problems.push(`packages/${name}: ${errors.join(" ")}`);
    continue;
  }
  if (manifest.id !== name) {
    problems.push(`packages/${name}: the folder must be named after its id, "${manifest.id}".`);
    continue;
  }
  const zip = writeZip(files);
  const file = `${manifest.id}-${manifest.version}.zip`;
  zips.set(file, zip);
  entries.push({
    id: manifest.id,
    kind,
    name: manifest.name,
    version: manifest.version,
    ...(manifest.author ? { author: manifest.author } : {}),
    ...(manifest.description ? { description: manifest.description } : {}),
    download: `${base}/dist/${file}`,
    sha256: sha256(zip),
    size: zip.length,
    permissions: { network: manifest.permissions?.network ?? [] },
    runsCode: runsCode(kind, manifest),
  });
}

const listings = join(market, "listings");
for (const name of existsSync(listings) ? readdirSync(listings).filter((file) => file.endsWith(".json")).sort() : []) {
  let entry;
  try {
    entry = JSON.parse(readFileSync(join(listings, name), "utf8"));
  } catch (error) {
    problems.push(`listings/${name}: ${error.message}`);
    continue;
  }
  const errors = entryProblems(entry);
  if (errors.length) {
    problems.push(`listings/${name}: ${errors.join(" ")}`);
    continue;
  }
  if (verify) {
    try {
      const response = await fetch(entry.download, { redirect: "follow" });
      if (!response.ok) throw new Error(`the download answered ${response.status}`);
      const bytes = Buffer.from(await response.arrayBuffer());
      if (sha256(bytes) !== entry.sha256) throw new Error("the download doesn't match its sha256");
      if (entry.size && bytes.length !== entry.size) throw new Error(`the download is ${bytes.length} bytes, not ${entry.size}`);
      const { kind, manifest, errors: packageErrors } = checkPackage(readZip(bytes));
      if (packageErrors.length) throw new Error(packageErrors.join(" "));
      if (kind !== entry.kind || manifest.id !== entry.id || manifest.version !== entry.version) {
        throw new Error(`the download is ${kind} ${manifest.id} ${manifest.version}, not what the listing says`);
      }
      if (runsCode(kind, manifest) !== Boolean(entry.runsCode)) throw new Error(`runsCode must be ${runsCode(kind, manifest)}`);
      const declared = [...(manifest.permissions?.network ?? [])].sort().join(" ");
      if (declared !== [...(entry.permissions?.network ?? [])].sort().join(" ")) throw new Error("its network permissions don't match the package's");
    } catch (error) {
      problems.push(`listings/${name}: ${error.message}`);
      continue;
    }
  }
  entries.push(entry);
}

const seen = new Set();
for (const entry of entries) {
  const key = `${entry.kind}:${entry.id}`;
  if (seen.has(key)) problems.push(`${entry.kind} "${entry.id}" is listed twice.`);
  seen.add(key);
}
entries.sort((a, b) => a.kind.localeCompare(b.kind) || a.id.localeCompare(b.id) || (version(a.version) > version(b.version) ? -1 : 1));

if (problems.length) {
  for (const problem of problems) console.error(`✗ ${problem}`);
  process.exit(1);
}

const index = `${JSON.stringify({ consoleplusApi: API, entries }, null, 2)}\n`;
const indexPath = join(market, "index.json");
const dist = join(market, "dist");
if (check) {
  const stale = [];
  if (!existsSync(indexPath) || readFileSync(indexPath, "utf8") !== index) stale.push("index.json");
  for (const [file, zip] of zips) {
    if (!existsSync(join(dist, file)) || !readFileSync(join(dist, file)).equals(zip)) stale.push(`dist/${file}`);
  }
  for (const file of existsSync(dist) ? readdirSync(dist) : []) if (!zips.has(file)) stale.push(`dist/${file} (no longer built)`);
  if (stale.length) {
    console.error(`Out of date: ${stale.join(", ")}. Run node marketplace/tools/build-index.mjs and commit the result.`);
    process.exit(1);
  }
  console.log(`index.json and dist/ are up to date (${entries.length} entries).`);
} else {
  mkdirSync(dist, { recursive: true });
  for (const file of readdirSync(dist)) if (!zips.has(file)) rmSync(join(dist, file));
  for (const [file, zip] of zips) writeFileSync(join(dist, file), zip);
  writeFileSync(indexPath, index);
  console.log(`Wrote index.json with ${entries.length} entries and ${zips.size} packages in dist/.`);
}
