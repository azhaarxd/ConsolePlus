// Focus options for controls inside a Control Center sheet. Every row can leave downwards to
// the dock: inside the sheet the next row is found first.

import { tick } from "svelte";
import { focusManager, type FocusableOptions } from "../../../focus.svelte";

export function sheetItem(
  id: string,
  row: number,
  extra: Partial<FocusableOptions> = {},
): FocusableOptions {
  return { id, scope: "control-center", zone: "cc-sheet", row, col: 0, downZone: "cc-dock", ...extra };
}

/** Runs `apply` once input pauses, so holding a direction doesn't queue a command per step. */
export function settle<T>(apply: (value: T) => unknown, ms = 140): (value: T) => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (value: T) => {
    clearTimeout(timer);
    timer = setTimeout(() => void apply(value), ms);
  };
}

/** After a sheet's rows load: if focus is still on the dock or on a row that was there before
 *  loading (`interim`), move it to `firstId`. */
export async function focusLoadedRow(firstId: string, interim: string[] = []): Promise<void> {
  await tick();
  const current = focusManager.focusedId ?? "";
  if (current.startsWith("cc-dock-") || interim.includes(current)) {
    focusManager.focus(firstId, { playSound: false });
  }
}
