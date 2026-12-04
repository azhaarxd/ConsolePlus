// The rules Console+ applies to themes, plugins and catalogs (src-tauri/src/themes.rs), for
// checking packages before they're published, plus a small zip reader and writer. No
// dependencies: Node 22 or later.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { crc32, deflateRawSync, inflateRawSync } from "node:zlib";

export const API = 1;
export const LIMITS = {
  archive: 20 << 20,
  unpacked: 64 << 20,
  file: 16 << 20,
  files: 400,
  css: 256 << 10,
  manifest: 256 << 10,
  hosts: 8,
};
export const FILE_TYPES = [
  "json", "html", "js", "mjs", "css", "png", "jpg", "jpeg", "webp", "gif", "svg", "woff", "woff2",
  "ttf", "otf", "wav", "ogg", "mp3", "webm", "mp4", "txt", "md",
];
const IMAGES = ["png", "jpg", "jpeg", "webp", "gif", "svg"];
const FONTS = ["woff", "woff2", "ttf", "otf"];
const SOUNDS = ["wav", "ogg", "mp3"];
const VIDEOS = ["webm", "mp4"];
export const TOKENS = [
  "--accent", "--accent-rgb", "--bg-card", "--bg-card-hover", "--bg-deep", "--bg-elevated",
  "--bg-pill-focus", "--bg-pill-rest", "--bg-sheet", "--bg-smoke", "--border-bright", "--border-subtle",
  "--fg", "--fg-rgb", "--focus-ring-color", "--focus-ring-width", "--font-ui", "--ps-amber", "--ps-blue",
  "--ps-blue-deep", "--ps-cyan", "--ps-danger", "--ps-online", "--ps-void", "--radius-lg", "--radius-md",
  "--radius-pill", "--radius-sm", "--shade-rgb", "--system-wall", "--text-muted", "--text-primary",
  "--text-secondary",
];
const SOUND_KEYS = ["nav", "select", "back", "tab", "ccOpen", "ccClose", "notify", "launch", "boot", "ambient"];
const SCREENS = ["home", "media", "apps"];
const SLOTS = ["home", "control-center", "media"];

export const extension = (path) => (path.includes(".") ? path.slice(path.lastIndexOf(".") + 1).toLowerCase() : "");

export function validId(id) {
  return typeof id === "string" && /^[a-z0-9][a-z0-9-]{1,47}$/.test(id);
}

/** [major, minor, patch], or null. */
export function version(text) {
  if (typeof text !== "string") return null;
  const parts = text.split(".");
  if (parts.length !== 3 || !parts.every((part) => /^\d{1,6}$/.test(part))) return null;
  return parts.map(Number);
}

export function safeRelative(path, file) {
  return (
    typeof path === "string" &&
    path.length > 0 &&
    Buffer.byteLength(path) <= 200 &&
    !path.startsWith("/") &&
    path.split("/").every((part) => part.length > 0 && !part.startsWith(".") && /^[A-Za-z0-9._-]+$/.test(part)) &&
    (!file || FILE_TYPES.includes(extension(path)))
  );
}

export function safeTokenValue(value) {
  const lower = String(value).toLowerCase();
  return (
    typeof value === "string" &&
    value.trim().length > 0 &&
    value.length <= 120 &&
    /^[A-Za-z0-9 #.,%()\-+/"]+$/.test(value) &&
    !lower.includes("url") &&
    !lower.includes("image") &&
    !lower.includes("expression")
  );
}

export function validHost(host) {
  if (typeof host !== "string" || host.length > 100 || !host.includes(".")) return false;
  const labels = host.split(".");
  return (
    labels.every((label) => label.length >= 1 && label.length <= 63 && /^[a-z0-9-]+$/.test(label) && !label.startsWith("-") && !label.endsWith("-")) &&
    /^[a-z]+$/.test(labels[labels.length - 1]) &&
    !host.endsWith(".local") &&
    !host.endsWith(".localhost")
  );
}

export function httpsUrl(text) {
  try {
    const url = new URL(text);
    return url.protocol === "https:" && Boolean(url.hostname) && !url.username && !url.password && text.length <= 500;
  } catch {
    return false;
  }
}

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const hexColour = (text) => typeof text === "string" && /^#[0-9a-fA-F]{6}$/.test(text);

function shortText(errors, field, text, limit, required) {
  if (text !== undefined && typeof text !== "string") return errors.push(`${field} must be text.`);
  const value = text ?? "";
  if (required && !value.trim()) errors.push(`The manifest has no ${field}.`);
  if ([...value].length > limit || /[\u0000-\u001f\u007f-\u009f]/.test(value)) errors.push(`The ${field} is longer than ${limit} characters or has control characters.`);
}

function common(errors, manifest, api = manifest.consoleplusApi) {
  if (api !== API) errors.push(`consoleplusApi must be ${API}.`);
  if (!validId(manifest.id)) errors.push(`"${manifest.id}" isn't a valid id (2 to 48 lowercase letters, digits and dashes).`);
  if (!version(manifest.version)) errors.push(`"${manifest.version}" isn't a version like 1.0.0.`);
  shortText(errors, "name", manifest.name, 40, true);
  shortText(errors, "author", manifest.author, 60, false);
  shortText(errors, "description", manifest.description, 300, false);
}

function checkFile(errors, has, field, path, types) {
  if (!safeRelative(path, true) || !types.includes(extension(path))) errors.push(`The ${field} path "${path}" isn't allowed.`);
  else if (!has(path)) errors.push(`The ${field} file "${path}" is missing.`);
}

function checkMap(errors, value, field) {
  if (value === undefined) return {};
  if (!isObject(value)) {
    errors.push(`${field} must be an object.`);
    return {};
  }
  return value;
}

/** Problems with a stylesheet, as themes.rs's sanitize_css finds them. */
export function cssProblems(css, has) {
  if (Buffer.byteLength(css) > LIMITS.css) return ["The stylesheet is larger than 256 KB."];
  let text = "";
  let rest = css;
  for (;;) {
    const start = rest.indexOf("/*");
    if (start < 0) break;
    const end = rest.indexOf("*/", start + 2);
    if (end < 0) return ["A comment isn't closed."];
    text += rest.slice(0, start) + " ";
    rest = rest.slice(end + 2);
  }
  text += rest;
  const lower = text.toLowerCase();
  const problems = [];
  for (const banned of ["@import", "\\", "expression(", "javascript:", "-moz-binding", "behavior", "image-set(", "src(", "@namespace", "</"]) {
    if (lower.includes(banned)) problems.push(`The stylesheet uses "${banned}", which themes can't.`);
  }
  for (const match of lower.matchAll(/url\(/g)) {
    const inner = text.slice(match.index + 4);
    const close = inner.indexOf(")");
    if (close < 0) {
      problems.push("A url( isn't closed.");
      break;
    }
    const raw = inner.slice(0, close).trim();
    const path = /^"(.*)"$/.exec(raw)?.[1] ?? /^'(.*)'$/.exec(raw)?.[1] ?? raw;
    if (!safeRelative(path, true) || ![...IMAGES, ...FONTS].includes(extension(path))) problems.push(`url(${raw}) isn't one of the theme's own images or fonts.`);
    else if (!has(path)) problems.push(`url(${raw}) names a file the theme doesn't have.`);
  }
  return problems;
}

/**
 * Problems with a package: `files` maps each relative path to its bytes. Returns the kind,
 * the manifest and a list of problems (empty when it would install).
 */
export function checkPackage(files) {
  const errors = [];
  const paths = [...files.keys()];
  const has = (path) => files.has(path);
  let total = 0;
  for (const [path, bytes] of files) {
    total += bytes.length;
    if (!safeRelative(path, true)) errors.push(`"${path}" isn't allowed in a package (only plain names and known file types).`);
    if (bytes.length > LIMITS.file) errors.push(`"${path}" is larger than 16 MB.`);
  }
  if (paths.length > LIMITS.files) errors.push(`It has more than ${LIMITS.files} files.`);
  if (total > LIMITS.unpacked) errors.push("It's larger than 64 MB unpacked.");

  const kind = has("theme.json") ? "theme" : has("plugin.json") ? "plugin" : null;
  if (!kind) return { kind, manifest: null, errors: [...errors, "There's no theme.json or plugin.json in it."] };
  if (has("theme.json") && has("plugin.json")) errors.push("It has both a theme.json and a plugin.json.");
  const raw = files.get(`${kind}.json`);
  if (raw.length > LIMITS.manifest) return { kind, manifest: null, errors: [...errors, `Its ${kind}.json is too large.`] };
  let manifest;
  try {
    manifest = JSON.parse(raw.toString("utf8"));
  } catch (error) {
    return { kind, manifest: null, errors: [...errors, `Its ${kind}.json can't be read: ${error.message}`] };
  }
  if (!isObject(manifest)) return { kind, manifest: null, errors: [...errors, `Its ${kind}.json isn't an object.`] };
  common(errors, manifest);

  if (kind === "theme") {
    for (const [token, value] of Object.entries(checkMap(errors, manifest.tokens, "tokens"))) {
      if (!TOKENS.includes(token)) errors.push(`"${token}" isn't a token themes can set.`);
      else if (!safeTokenValue(value)) errors.push(`The value of ${token} isn't allowed.`);
    }
    const fonts = manifest.fonts ?? [];
    if (!Array.isArray(fonts)) errors.push("fonts must be a list.");
    else {
      if (fonts.length > 8) errors.push("A theme can add at most 8 fonts.");
      for (const font of fonts) {
        if (!isObject(font) || typeof font.family !== "string" || !/^[A-Za-z0-9 _-]{1,40}$/.test(font.family)) {
          errors.push(`The font family "${font?.family}" isn't allowed.`);
          continue;
        }
        const weightOk = font.weight === undefined || ["normal", "bold"].includes(font.weight) || /^\d{3}( \d{3})*$/.test(font.weight);
        const styleOk = font.style === undefined || ["normal", "italic"].includes(font.style);
        if (!weightOk || !styleOk) errors.push(`The weight or style of "${font.family}" isn't allowed.`);
        checkFile(errors, has, "font", font.src, FONTS);
      }
    }
    for (const [key, path] of Object.entries(checkMap(errors, manifest.sounds, "sounds"))) {
      if (!SOUND_KEYS.includes(key)) errors.push(`"${key}" isn't a sound themes can replace.`);
      else checkFile(errors, has, "sound", path, SOUNDS);
    }
    for (const [key, path] of Object.entries(checkMap(errors, manifest.wallpapers, "wallpapers"))) {
      if (!SCREENS.includes(key)) errors.push(`"${key}" isn't a screen with a wallpaper.`);
      else checkFile(errors, has, "wallpaper", path, [...IMAGES, ...VIDEOS]);
    }
    if (manifest.backdrop !== undefined) {
      const backdrop = manifest.backdrop;
      const colours = isObject(backdrop) && Array.isArray(backdrop.ribbons) && backdrop.ribbons.length === 2 &&
        Array.isArray(backdrop.base) && backdrop.base.length === 4 ? [...backdrop.ribbons, ...backdrop.base, backdrop.highlight] : null;
      if (!colours) errors.push("backdrop needs two ribbons, a highlight and four base colours.");
      else for (const bad of colours.filter((colour) => !hexColour(colour))) errors.push(`The backdrop colour "${bad}" isn't a colour like #1a2b3c.`);
    }
    if (manifest.css !== undefined) {
      checkFile(errors, has, "stylesheet", manifest.css, ["css"]);
      if (has(manifest.css)) errors.push(...cssProblems(files.get(manifest.css).toString("utf8"), has));
    }
    for (const [key, path] of Object.entries(checkMap(errors, manifest.screens, "screens"))) {
      if (!SCREENS.includes(key)) errors.push(`"${key}" isn't a screen themes can replace.`);
      else checkFile(errors, has, "screen", path, ["html"]);
    }
  } else {
    const widgets = manifest.widgets;
    if (!Array.isArray(widgets) || widgets.length < 1 || widgets.length > 3) errors.push("A plugin has one to three widgets.");
    for (const widget of Array.isArray(widgets) ? widgets : []) {
      if (!isObject(widget)) {
        errors.push("Each widget must be an object.");
        continue;
      }
      if (!SLOTS.includes(widget.slot)) errors.push(`"${widget.slot}" isn't a place for widgets.`);
      shortText(errors, "widget title", widget.title, 30, true);
      checkFile(errors, has, "widget", widget.entry, ["html"]);
    }
    const network = manifest.permissions?.network ?? [];
    if (!Array.isArray(network)) errors.push("permissions.network must be a list.");
    else {
      if (network.length > LIMITS.hosts) errors.push(`A plugin can name at most ${LIMITS.hosts} hosts.`);
      for (const bad of network.filter((host) => !validHost(host))) errors.push(`"${bad}" isn't a host name a plugin can reach.`);
    }
  }
  return { kind, manifest, errors };
}

/** Whether a package runs its own pages (theme screens or plugin widgets). */
export const runsCode = (kind, manifest) => kind === "plugin" || Object.keys(manifest.screens ?? {}).length > 0;

/** Problems with one catalog entry, as themes.rs's parse_catalog finds them. */
export function entryProblems(entry) {
  const errors = [];
  if (!isObject(entry)) return ["It isn't an object."];
  common(errors, entry, API);
  if (!["theme", "plugin"].includes(entry.kind)) errors.push('kind must be "theme" or "plugin".');
  if (!httpsUrl(entry.download)) errors.push("Its download isn't an https:// link.");
  if (typeof entry.sha256 !== "string" || !/^[0-9a-f]{64}$/.test(entry.sha256)) errors.push("Its sha256 isn't 64 lowercase hex digits.");
  const shots = entry.screenshots ?? [];
  if (!Array.isArray(shots) || shots.length > 6 || !shots.every(httpsUrl)) errors.push("Its screenshots must be at most six https:// links.");
  const network = entry.permissions?.network ?? [];
  if (!Array.isArray(network) || network.length > LIMITS.hosts || !network.every(validHost)) errors.push("Its network permissions aren't valid host names.");
  return errors;
}

/** Junk an archive or folder may carry that isn't part of a package. */
export const junk = (path) => path.split("/").some((part) => part.startsWith(".") || part === "__MACOSX" || part === "Thumbs.db");

/** A package folder's files, by relative path with "/" separators. Junk is left out. */
export function readFolder(folder) {
  const files = new Map();
  const walk = (dir) => {
    for (const name of readdirSync(dir).sort()) {
      const full = join(dir, name);
      const path = relative(folder, full).split(sep).join("/");
      if (junk(path)) continue;
      if (statSync(full).isDirectory()) walk(full);
      else files.set(path, readFileSync(full));
    }
  };
  walk(folder);
  return files;
}

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/** A zip of `files`, the same bytes for the same files: sorted, a fixed date, deflated. */
export function writeZip(files) {
  const local = [];
  const central = [];
  let offset = 0;
  const DOS_TIME = 0;
  const DOS_DATE = (1 << 5) | 1; // 1980-01-01
  for (const path of [...files.keys()].sort()) {
    const data = files.get(path);
    const name = Buffer.from(path, "utf8");
    const packed = deflateRawSync(data, { level: 9 });
    const stored = packed.length >= data.length;
    const body = stored ? data : packed;
    const crc = crc32(data) >>> 0;
    const header = Buffer.alloc(30);
    header.writeUInt32LE(0x04034b50, 0);
    header.writeUInt16LE(20, 4);
    header.writeUInt16LE(0x0800, 6);
    header.writeUInt16LE(stored ? 0 : 8, 8);
    header.writeUInt16LE(DOS_TIME, 10);
    header.writeUInt16LE(DOS_DATE, 12);
    header.writeUInt32LE(crc, 14);
    header.writeUInt32LE(body.length, 18);
    header.writeUInt32LE(data.length, 22);
    header.writeUInt16LE(name.length, 26);
    header.writeUInt16LE(0, 28);
    local.push(header, name, body);
    const entry = Buffer.alloc(46);
    entry.writeUInt32LE(0x02014b50, 0);
    entry.writeUInt16LE((3 << 8) | 20, 4); // Unix, so the mode below is read.
    entry.writeUInt16LE(20, 6);
    entry.writeUInt16LE(0x0800, 8);
    entry.writeUInt16LE(stored ? 0 : 8, 10);
    entry.writeUInt16LE(DOS_TIME, 12);
    entry.writeUInt16LE(DOS_DATE, 14);
    entry.writeUInt32LE(crc, 16);
    entry.writeUInt32LE(body.length, 20);
    entry.writeUInt32LE(data.length, 24);
    entry.writeUInt16LE(name.length, 28);
    entry.writeUInt32LE((0o100644 << 16) >>> 0, 38);
    entry.writeUInt32LE(offset, 42);
    central.push(entry, name);
    offset += header.length + name.length + body.length;
  }
  const directory = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.size, 8);
  end.writeUInt16LE(files.size, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...local, directory, end]);
}

/**
 * A zip's files by path, the way Console+ reads one: links, odd names and sizes past the
 * limits are refused, junk is skipped, and a single top folder is looked into.
 */
export function readZip(bytes) {
  if (bytes.length > LIMITS.archive) throw new Error("The package is larger than 20 MB.");
  const endAt = bytes.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
  if (endAt < 0) throw new Error("It isn't a zip archive.");
  const count = bytes.readUInt16LE(endAt + 10);
  let at = bytes.readUInt32LE(endAt + 16);
  const entries = [];
  let total = 0;
  for (let i = 0; i < count; i++) {
    if (bytes.readUInt32LE(at) !== 0x02014b50) throw new Error("The zip's directory is damaged.");
    const method = bytes.readUInt16LE(at + 10);
    const crc = bytes.readUInt32LE(at + 16);
    const packedSize = bytes.readUInt32LE(at + 20);
    const size = bytes.readUInt32LE(at + 24);
    const nameLength = bytes.readUInt16LE(at + 28);
    const extraLength = bytes.readUInt16LE(at + 30);
    const commentLength = bytes.readUInt16LE(at + 32);
    const madeBy = bytes.readUInt16LE(at + 4) >> 8;
    const mode = bytes.readUInt32LE(at + 38) >>> 16;
    const localAt = bytes.readUInt32LE(at + 42);
    const name = bytes.subarray(at + 46, at + 46 + nameLength).toString("utf8");
    at += 46 + nameLength + extraLength + commentLength;
    if (madeBy === 3 && (mode & 0o170000) === 0o120000) throw new Error(`"${name}" is a link, which packages can't have.`);
    if (name.includes("\\") || name.startsWith("/") || name.split("/").includes("..")) throw new Error(`"${name}" isn't a plain path.`);
    const dir = name.endsWith("/");
    total += size;
    if (size > LIMITS.file) throw new Error(`"${name}" is larger than 16 MB.`);
    if (total > LIMITS.unpacked) throw new Error("It's larger than 64 MB unpacked.");
    if (dir || junk(name)) continue;
    const localNameLength = bytes.readUInt16LE(localAt + 26);
    const localExtraLength = bytes.readUInt16LE(localAt + 28);
    const start = localAt + 30 + localNameLength + localExtraLength;
    const body = bytes.subarray(start, start + packedSize);
    const data = method === 0 ? Buffer.from(body) : method === 8 ? inflateRawSync(body) : null;
    if (!data) throw new Error(`"${name}" uses a compression Console+ can't read.`);
    if (data.length !== size || (crc32(data) >>> 0) !== crc) {
      throw new Error(`"${name}" is damaged.`);
    }
    entries.push([name, data]);
  }
  if (entries.length > LIMITS.files) throw new Error(`It has more than ${LIMITS.files} files.`);
  const atTop = entries.some(([name]) => name === "theme.json" || name === "plugin.json");
  const tops = new Set(entries.map(([name]) => name.split("/")[0]));
  const prefix = !atTop && tops.size === 1 && entries.every(([name]) => name.includes("/")) ? `${[...tops][0]}/` : "";
  return new Map(entries.map(([name, data]) => [name.slice(prefix.length), data]));
}
