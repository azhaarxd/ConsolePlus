// Where a library game comes from, in words: for search results, game info and badges.
import type { Game } from "./types";

export const PLATFORM_NAMES: Record<string, { name: string; short: string }> = {
  nes: { name: "NES", short: "NES" },
  snes: { name: "Super Nintendo", short: "SNES" },
  n64: { name: "Nintendo 64", short: "N64" },
  gb: { name: "Game Boy", short: "GB" },
  gbc: { name: "Game Boy Color", short: "GBC" },
  gba: { name: "Game Boy Advance", short: "GBA" },
  nds: { name: "Nintendo DS", short: "DS" },
  "3ds": { name: "Nintendo 3DS", short: "3DS" },
  gamecube: { name: "GameCube", short: "GC" },
  wii: { name: "Wii", short: "Wii" },
  gcwii: { name: "GameCube / Wii", short: "GC/Wii" },
  wiiu: { name: "Wii U", short: "Wii U" },
  switch: { name: "Switch", short: "Switch" },
  psx: { name: "PlayStation", short: "PS1" },
  ps2: { name: "PlayStation 2", short: "PS2" },
  psp: { name: "PSP", short: "PSP" },
  ps3: { name: "PlayStation 3", short: "PS3" },
  megadrive: { name: "Mega Drive", short: "MD" },
};

export const CLOUD_NAMES: Record<string, string> = {
  geforcenow: "GeForce NOW",
  xcloud: "Xbox Cloud Gaming",
  luna: "Amazon Luna",
  boosteroid: "Boosteroid",
};

export const EMULATOR_NAMES: Record<string, string> = {
  retroarch: "RetroArch", dolphin: "Dolphin", pcsx2: "PCSX2", duckstation: "DuckStation",
  ppsspp: "PPSSPP", rpcs3: "RPCS3", ryujinx: "Ryujinx", cemu: "Cemu", melonds: "melonDS",
  mgba: "mGBA", azahar: "Azahar",
};

/** "Steam", "Game Boy Advance (mGBA)", "Xbox Cloud Gaming"… */
export function sourceLabel(game: Game): string {
  switch (game.source) {
    case "steam": return "Steam";
    case "lutris": return "Lutris";
    case "drive": return "External Drive";
    case "cloud": return CLOUD_NAMES[game.cloudService ?? ""] ?? "Cloud Gaming";
    case "emulator": {
      const platform = PLATFORM_NAMES[game.platform ?? ""]?.name ?? "Emulated";
      const emulator = EMULATOR_NAMES[game.emulatorId ?? ""];
      return emulator ? `${platform} (${emulator})` : platform;
    }
    default: return "Full Game";
  }
}

/** A short tag for a game tile's corner, for games that aren't native PC games. */
export function sourceBadge(game: Game): string | undefined {
  if (game.source === "emulator") return PLATFORM_NAMES[game.platform ?? ""]?.short;
  return undefined;
}
