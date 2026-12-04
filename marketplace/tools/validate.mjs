#!/usr/bin/env node
// Checks themes and plugins the way Console+ will when it installs them.
//
//   node marketplace/tools/validate.mjs [folder | package.zip | listing.json]...
//
// With no arguments it checks every package in marketplace/packages and every listing in
// marketplace/listings. Exits with 1 if anything would be refused.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkPackage, entryProblems, readFolder, readZip } from "./lib.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const market = join(here, "..");
const listFolder = (folder) => (existsSync(folder) ? readdirSync(folder).sort().map((name) => join(folder, name)) : []);
const targets = process.argv.length > 2
  ? process.argv.slice(2)
  : [...listFolder(join(market, "packages")), ...listFolder(join(market, "listings")).filter((path) => path.endsWith(".json"))];

let failed = 0;
for (const target of targets) {
  let problems;
  let label = target;
  try {
    if (target.endsWith(".json") && !statSync(target).isDirectory()) {
      problems = entryProblems(JSON.parse(readFileSync(target, "utf8")));
      label = `${target} (listing)`;
    } else {
      const files = statSync(target).isDirectory() ? readFolder(target) : readZip(readFileSync(target));
      const result = checkPackage(files);
      problems = result.errors;
      if (result.manifest) label = `${target} (${result.kind} ${result.manifest.id} ${result.manifest.version})`;
    }
  } catch (error) {
    problems = [error.message];
  }
  if (problems.length) {
    failed++;
    console.log(`✗ ${label}`);
    for (const problem of problems) console.log(`    ${problem}`);
  } else {
    console.log(`✓ ${label}`);
  }
}
if (!targets.length) console.log("Nothing to check.");
process.exit(failed ? 1 : 0);
