// Which controller's buttons the prompts show, and which face button confirms.
//
// The main window works this out from the connected pad and Settings and publishes it
// here. Other Console+ windows (the keyboard over apps) share the same storage, so they
// follow along without their own settings.

import type { ControllerButton } from "./types";

export type PromptFamily = "playstation" | "xbox" | "nintendo" | "generic";
export type PromptSetting = "auto" | PromptFamily;
export type ConfirmSetting = "auto" | "south" | "east";
/** Where a face button sits, whatever it's called. */
export type FacePosition = "south" | "east" | "west" | "north";

const STORAGE_KEY = "consoleplus.prompts";
const FAMILIES: PromptFamily[] = ["playstation", "xbox", "nintendo", "generic"];

function stored(): { family: PromptFamily; confirmEast: boolean } {
  try {
    const value = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "null") as { family?: string; confirmEast?: boolean } | null;
    if (value && FAMILIES.includes(value.family as PromptFamily)) {
      return { family: value.family as PromptFamily, confirmEast: Boolean(value.confirmEast) };
    }
  } catch {
    // Unreadable: defaults.
  }
  return { family: "playstation", confirmEast: false };
}

class Prompts {
  family = $state<PromptFamily>("playstation");
  /** Confirm is the right face button, as on Nintendo pads; Back is then the bottom one. */
  confirmEast = $state(false);

  constructor() {
    if (typeof window === "undefined") return;
    Object.assign(this, stored());
    window.addEventListener("storage", (event) => {
      if (event.key === STORAGE_KEY) Object.assign(this, stored());
    });
  }

  set(family: PromptFamily, confirmEast: boolean): void {
    if (family === this.family && confirmEast === this.confirmEast) return;
    this.family = family;
    this.confirmEast = confirmEast;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ family, confirmEast }));
    } catch {
      // Prompts still follow in this window.
    }
  }

  /** The face button a pressed position means: positions swap when confirm is on the right. */
  logical(button: ControllerButton): ControllerButton {
    if (!this.confirmEast) return button;
    return button === "cross" ? "circle" : button === "circle" ? "cross" : button;
  }

  /** Where the button for an action sits on the pad. */
  position(button: ControllerButton): FacePosition | null {
    switch (this.logical(button)) {
      case "cross": return "south";
      case "circle": return "east";
      case "square": return "west";
      case "triangle": return "north";
      default: return null;
    }
  }

  /** What the family calls the Guide-style button, for sentences. */
  get guideName(): string {
    switch (this.family) {
      case "playstation": return "PS button";
      case "nintendo": return "Home button";
      default: return "Guide button";
    }
  }

  /** A button's name in a sentence, without an article: "circle button", "B button",
   *  "bottom button". */
  buttonWord(button: ControllerButton): string {
    const position = this.position(button);
    if (!position) return button === "ps" ? this.guideName : `${button} button`;
    if (this.family === "playstation") {
      return `${({ south: "cross", east: "circle", west: "square", north: "triangle" } as const)[position]} button`;
    }
    if (this.family === "generic") {
      return `${({ south: "bottom", east: "right", west: "left", north: "top" } as const)[position]} button`;
    }
    return `${FACE_LABELS[this.family][position]} button`;
  }

  /** What a face button is called, for sentences ("Press ✕", "Press A"). */
  faceName(button: ControllerButton): string {
    const position = this.position(button);
    if (!position) return button;
    return FACE_LABELS[this.family][position];
  }
}

export const FACE_LABELS: Record<PromptFamily, Record<FacePosition, string>> = {
  playstation: { south: "✕", east: "○", west: "□", north: "△" },
  xbox: { south: "A", east: "B", west: "X", north: "Y" },
  nintendo: { south: "B", east: "A", west: "Y", north: "X" },
  generic: { south: "the bottom button", east: "the right button", west: "the left button", north: "the top button" },
};

export const SHOULDER_LABELS: Record<PromptFamily, Record<"l1" | "r1" | "l2" | "r2", string>> = {
  playstation: { l1: "L1", r1: "R1", l2: "L2", r2: "R2" },
  xbox: { l1: "LB", r1: "RB", l2: "LT", r2: "RT" },
  nintendo: { l1: "L", r1: "R", l2: "ZL", r2: "ZR" },
  generic: { l1: "L1", r1: "R1", l2: "L2", r2: "R2" },
};

export const prompts = new Prompts();

/** The family a browser Gamepad id names, from its USB vendor. WebKitGTK and Chromium
 *  both include "Vendor: 054c" or a "054c-0ce6-" prefix. */
export function familyFromGamepadId(id: string | null): PromptFamily | null {
  if (!id) return null;
  const vendor = /vendor:\s*([0-9a-f]{4})/i.exec(id)?.[1] ?? /^([0-9a-f]{4})-[0-9a-f]{4}-/i.exec(id)?.[1];
  switch (vendor?.toLowerCase()) {
    case "054c": return "playstation";
    case "045e":
    case "28de": return "xbox";
    case "057e": return "nintendo";
    case undefined: break;
    default: return "generic";
  }
  if (/xbox|x-box/i.test(id)) return "xbox";
  if (/dualsense|dualshock|playstation|wireless controller/i.test(id)) return "playstation";
  if (/nintendo|switch|joy-con/i.test(id)) return "nintendo";
  return null;
}
