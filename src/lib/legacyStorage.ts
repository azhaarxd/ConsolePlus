// One-time move of localStorage keys saved under the launcher's former name (PlayDeck).
// "playdeck.ps5.pinned" becomes "consoleplus.pinned", "playdeck.doNotDisturb" becomes
// "consoleplus.doNotDisturb", and so on. Existing Console+ values are never overwritten.
// This module must be imported before anything that reads these keys.

const LEGACY_KEY = /^playdeck\.(?:ps5\.)?/;

export function migrateLegacyStorage(storage: Storage = window.localStorage): number {
  const legacyKeys: string[] = [];
  for (let i = 0; i < storage.length; i += 1) {
    const key = storage.key(i);
    if (key && LEGACY_KEY.test(key)) legacyKeys.push(key);
  }
  for (const key of legacyKeys) {
    const value = storage.getItem(key);
    const next = key.replace(LEGACY_KEY, "consoleplus.");
    if (value !== null && storage.getItem(next) === null) storage.setItem(next, value);
    storage.removeItem(key);
  }
  return legacyKeys.length;
}

try {
  migrateLegacyStorage();
} catch (error) {
  console.error("Console+: moving saved preferences", error);
}
