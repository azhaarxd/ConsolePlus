// Colours of the startup background, shared by the intro, the wake screen and profile selection
// (SystemBackdrop) so the three never change look between them. Picked in Settings → Wake Screen
// Colours. The SDDM greeter shader uses the cobalt values.
import type { WakeTheme } from "../types";

export type RGB = [number, number, number];

export type WakePalette = {
  /** The two ribbon bundles: the bright front one and the dimmer one behind it. */
  ribbons: [RGB, RGB];
  /** The highlight that travels along the ribbons. */
  highlight: RGB;
  moteCore: RGB;
  moteHalo: RGB;
  /** Radial background stops from the glow under the ribbons out to the edges. */
  base: [string, string, string, string];
  /** CSS filter tinting the profile screen's light motes. */
  particleFilter: string;
};

export const WAKE_PALETTES: Record<WakeTheme, WakePalette> = {
  cobalt: {
    ribbons: [[150, 190, 255], [118, 148, 255]],
    highlight: [235, 244, 255],
    moteCore: [235, 242, 255],
    moteHalo: [170, 200, 255],
    base: ["#0a1a40", "#071232", "#040a1d", "#02050e"],
    particleFilter: "none",
  },
  aurora: {
    ribbons: [[142, 255, 225], [96, 210, 205]],
    highlight: [225, 255, 248],
    moteCore: [225, 255, 246],
    moteHalo: [150, 240, 220],
    base: ["#08323a", "#052530", "#03151c", "#010a0d"],
    particleFilter: "hue-rotate(95deg) saturate(1.15)",
  },
  violet: {
    ribbons: [[199, 176, 255], [150, 120, 240]],
    highlight: [244, 236, 255],
    moteCore: [240, 229, 255],
    moteHalo: [190, 170, 255],
    base: ["#1f1550", "#150e38", "#0b0820", "#050410"],
    particleFilter: "hue-rotate(210deg) saturate(1.2)",
  },
  ember: {
    ribbons: [[255, 190, 133], [235, 128, 100]],
    highlight: [255, 244, 228],
    moteCore: [255, 240, 214],
    moteHalo: [255, 190, 150],
    base: ["#3d1b16", "#2a1210", "#160b0d", "#0a0506"],
    particleFilter: "hue-rotate(300deg) saturate(1.25)",
  },
};

export function wakePalette(theme: WakeTheme | undefined): WakePalette {
  return WAKE_PALETTES[theme ?? "cobalt"] ?? WAKE_PALETTES.cobalt;
}
