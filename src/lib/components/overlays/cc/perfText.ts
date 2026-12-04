// Shared wording for performance figures.

import type { GpuFigures, PerfSnapshot } from "../../../api";
import type { OverlayPreset } from "../../../types";

export const PRESETS: OverlayPreset[] = ["off", "fps", "compact", "full"];
export const PRESET_NAMES: Record<OverlayPreset, string> = {
  off: "Off",
  fps: "Frame Rate",
  compact: "Compact",
  full: "Detailed",
};

export function percentText(value: number | null | undefined): string {
  return value == null ? "–" : `${Math.round(value)}%`;
}

export function tempText(value: number | null | undefined): string {
  return value == null ? "" : `${Math.round(value)} °C`;
}

export function gibText(bytes: number | null | undefined): string {
  return bytes == null ? "–" : `${(bytes / 1024 ** 3).toFixed(1)} GB`;
}

/** The GPU the figures are about: the discrete one if it's awake, else the first. */
export function mainGpu(snapshot: PerfSnapshot): GpuFigures | undefined {
  return snapshot.gpus.find((gpu) => !gpu.asleep && (gpu.kind === "nvidia" || gpu.kind === "amd"))
    ?? snapshot.gpus.find((gpu) => !gpu.asleep)
    ?? snapshot.gpus[0];
}

export function gpuLine(gpu: GpuFigures): string {
  if (gpu.asleep) return "Asleep";
  const parts = [
    gpu.busyPercent != null ? percentText(gpu.busyPercent) : null,
    gpu.clockMhz != null ? `${gpu.clockMhz} MHz` : null,
    tempText(gpu.temp) || null,
  ].filter(Boolean);
  return parts.length ? parts.join(" · ") : "Active";
}

/** Polls `read` every second while mounted, calling `onValue` with each result. */
export function poll<T>(read: () => Promise<T>, onValue: (value: T) => void, ms = 1000): () => void {
  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const tick = async () => {
    try {
      const value = await read();
      if (!stopped) onValue(value);
    } catch {
      // Keep the last figures.
    }
    if (!stopped) timer = setTimeout(tick, ms);
  };
  void tick();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}
