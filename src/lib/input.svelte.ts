// Unified controller + keyboard input layer.
// Sources:
//   1. Backend "input:button" events via src/lib/api.ts (authoritative when active)
//   2. Browser Gamepad API fallback (automatically yields when backend pushes events)
//   3. Keyboard development controls
// Also exposes live controller diagnostics for the Settings -> Controller Test screen.

import { listen_event } from "./api";
import type { ControllerButton } from "./types";
import { unlockAudio } from "./sound";
import { initPointerGestures } from "./pointer";
import { prompts } from "./prompts.svelte";

export type ButtonHandler = (button: ControllerButton) => void;

const DIRECTIONAL_BUTTONS = new Set<ControllerButton>([
  "up",
  "down",
  "left",
  "right",
]);

const STANDARD_GAMEPAD_MAP: Array<[number, ControllerButton]> = [
  [0, "cross"],
  [1, "circle"],
  [2, "square"],
  [3, "triangle"],
  [4, "l1"],
  [5, "r1"],
  [6, "l2"],
  [7, "r2"],
  [8, "share"],
  [9, "options"],
  [12, "up"],
  [13, "down"],
  [14, "left"],
  [15, "right"],
  [16, "ps"],
];

class ControllerDiagnostics {
  pressedButtons = $state<Record<ControllerButton, boolean>>({
    cross: false,
    circle: false,
    square: false,
    triangle: false,
    up: false,
    down: false,
    left: false,
    right: false,
    l1: false,
    r1: false,
    l2: false,
    r2: false,
    options: false,
    share: false,
    ps: false,
  });
  leftStick = $state<{ x: number; y: number }>({ x: 0, y: 0 });
  rightStick = $state<{ x: number; y: number }>({ x: 0, y: 0 });
  lastInput = $state<"controller" | "desktop">("desktop");
  lastButton = $state<ControllerButton | null>(null);
  gamepadId = $state<string | null>(null);
}

export const controllerState = new ControllerDiagnostics();

let onButtonPressCallback: ButtonHandler | null = null;
let suspended = false;
let rafId: number | null = null;
let unlistenBackend: (() => void) | null = null;
let backendInputActiveUntil = 0;
let backendControllerConnected = false;

// Auto-repeat state for held D-Pad / stick directions
let heldDirection: ControllerButton | null = null;
let repeatStartTimer: ReturnType<typeof setTimeout> | null = null;
let repeatIntervalTimer: ReturnType<typeof setInterval> | null = null;

// Previous browser gamepad pressed set to detect edges
const browserPressed = new Set<ControllerButton>();

function clearDirectionRepeat(): void {
  heldDirection = null;
  if (repeatStartTimer) {
    clearTimeout(repeatStartTimer);
    repeatStartTimer = null;
  }
  if (repeatIntervalTimer) {
    clearInterval(repeatIntervalTimer);
    repeatIntervalTimer = null;
  }
}

function dispatchButtonEdge(physical: ControllerButton, pressed: boolean): void {
  // Diagnostics show the button where it is on the pad; the console acts on what it means
  // (the right face button confirms when Settings or a Nintendo pad says so).
  controllerState.pressedButtons[physical] = pressed;
  const button = prompts.logical(physical);
  if (pressed) {
    controllerState.lastInput = "controller";
    controllerState.lastButton = button;
    unlockAudio();
  }

  // While suspended for a running game, only allow PS (or Circle in mock) to pass through
  if (suspended && button !== "ps" && button !== "circle") {
    return;
  }

  if (DIRECTIONAL_BUTTONS.has(button)) {
    if (pressed) {
      if (heldDirection !== button) {
        clearDirectionRepeat();
        heldDirection = button;
        onButtonPressCallback?.(button);
        if (!suspended) {
          repeatStartTimer = setTimeout(() => {
            if (heldDirection === button && !suspended) {
              repeatIntervalTimer = setInterval(() => {
                if (heldDirection === button && !suspended) {
                  onButtonPressCallback?.(button);
                }
              }, 95);
            }
          }, 280);
        }
      }
    } else if (heldDirection === button) {
      clearDirectionRepeat();
    }
    return;
  }

  if (pressed) {
    onButtonPressCallback?.(button);
  }
}

function pollBrowserGamepad(): void {
  if (suspended) {
    rafId = null;
    return;
  }

  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  const pad = pads.find((p): p is Gamepad => Boolean(p && p.connected));

  if (pad) {
    if (controllerState.gamepadId !== pad.id) {
      controllerState.gamepadId = pad.id;
    }

    const lx = Math.abs(pad.axes[0] ?? 0) > 0.08 ? (pad.axes[0] ?? 0) : 0;
    const ly = Math.abs(pad.axes[1] ?? 0) > 0.08 ? (pad.axes[1] ?? 0) : 0;
    const rx = Math.abs(pad.axes[2] ?? 0) > 0.08 ? (pad.axes[2] ?? 0) : 0;
    const ry = Math.abs(pad.axes[3] ?? 0) > 0.08 ? (pad.axes[3] ?? 0) : 0;

    if (
      Math.abs(controllerState.leftStick.x - lx) > 0.02 ||
      Math.abs(controllerState.leftStick.y - ly) > 0.02
    ) {
      controllerState.leftStick = { x: lx, y: ly };
    }
    if (
      Math.abs(controllerState.rightStick.x - rx) > 0.02 ||
      Math.abs(controllerState.rightStick.y - ry) > 0.02
    ) {
      controllerState.rightStick = { x: rx, y: ry };
    }

    // Only emit fallback navigation events when backend "input:button" is quiet
    if (performance.now() >= backendInputActiveUntil) {
      const nextPressed = new Set<ControllerButton>();

      if (!backendControllerConnected) {
        for (const [index, btn] of STANDARD_GAMEPAD_MAP) {
          const b = pad.buttons[index];
          if (b && (b.pressed || b.value > 0.55)) {
            nextPressed.add(btn);
          }
        }
      }

      // Left analog stick directional thresholds with hysteresis
      const stickThreshold = browserPressed.has("left") || browserPressed.has("right") ? 0.36 : 0.58;
      const stickVThreshold = browserPressed.has("up") || browserPressed.has("down") ? 0.36 : 0.58;

      if ((pad.axes[0] ?? 0) < -stickThreshold) nextPressed.add("left");
      else if ((pad.axes[0] ?? 0) > stickThreshold) nextPressed.add("right");

      if ((pad.axes[1] ?? 0) < -stickVThreshold) nextPressed.add("up");
      else if ((pad.axes[1] ?? 0) > stickVThreshold) nextPressed.add("down");

      for (const btn of nextPressed) {
        if (!browserPressed.has(btn)) {
          browserPressed.add(btn);
          dispatchButtonEdge(btn, true);
        }
      }
      for (const btn of Array.from(browserPressed)) {
        if (!nextPressed.has(btn)) {
          browserPressed.delete(btn);
          dispatchButtonEdge(btn, false);
        }
      }
    }
  } else if (controllerState.gamepadId !== null) {
    controllerState.gamepadId = null;
  }

  rafId = requestAnimationFrame(pollBrowserGamepad);
}

function isEditableFocused(): boolean {
  const el = document.activeElement;
  if (!el) return false;
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
}

function mapKeyToButton(ev: KeyboardEvent): ControllerButton | null {
  const inInput = isEditableFocused();

  if (ev.key === "Escape") return "circle";
  if (ev.key === "F12" || (ev.key === "Home" && !inInput)) return "ps";

  if (inInput) {
    // Inside text input, allow Escape to exit input, keep typing keys intact
    return null;
  }

  switch (ev.key) {
    case "ArrowUp":
      return "up";
    case "ArrowDown":
      return "down";
    case "ArrowLeft":
      return "left";
    case "ArrowRight":
      return "right";
    case "Enter":
    case " ":
      return "cross";
    case "Backspace":
      return "circle";
    case "q":
    case "Q":
    case "[":
    case "PageUp":
      return "l1";
    case "e":
    case "E":
    case "]":
    case "PageDown":
      return "r1";
    case "o":
    case "O":
    case "ContextMenu":
    case "F1":
      return "options";
    case "`":
    case "p":
    case "P":
      return "ps";
    case "x":
    case "X":
      return "square";
    case "y":
    case "Y":
      return "triangle";
    default:
      return null;
  }
}

function markDesktopInput(): void {
  controllerState.lastInput = "desktop";
}

function handleKeyDown(ev: KeyboardEvent): void {
  markDesktopInput();
  if (isEditableFocused() && ev.key === "Escape") {
    (document.activeElement as HTMLElement)?.blur();
    ev.preventDefault();
    return;
  }

  const mapped = mapKeyToButton(ev);
  if (!mapped) return;
  if (ev.repeat && !["up", "down", "left", "right"].includes(mapped)) { ev.preventDefault(); return; }

  ev.preventDefault();
  unlockAudio();

  // Browser keyboard already handles OS key-repeat for Arrow keys
  controllerState.pressedButtons[mapped] = true;
  controllerState.lastButton = mapped;

  if (suspended && mapped !== "ps" && mapped !== "circle") {
    return;
  }
  onButtonPressCallback?.(mapped);
}

function handleKeyUp(ev: KeyboardEvent): void {
  const mapped = mapKeyToButton(ev);
  if (!mapped) return;
  controllerState.pressedButtons[mapped] = false;
}

export async function initInputSystem(handler: ButtonHandler): Promise<() => void> {
  onButtonPressCallback = handler;

  window.addEventListener("pointerdown", markDesktopInput, true);
  window.addEventListener("keydown", handleKeyDown);
  window.addEventListener("keyup", handleKeyUp);
  const stopGestures = initPointerGestures((button) => {
    if (suspended && button !== "ps" && button !== "circle") return;
    onButtonPressCallback?.(button);
  }, markDesktopInput);

  unlistenBackend = await listen_event("input:button", ({ button, pressed }) => {
    backendInputActiveUntil = performance.now() + 5000;
    if (browserPressed.delete(button) && pressed) return;
    dispatchButtonEdge(button, pressed);
  });

  if (!suspended && rafId === null) {
    rafId = requestAnimationFrame(pollBrowserGamepad);
  }

  return () => {
    clearDirectionRepeat();
    window.removeEventListener("pointerdown", markDesktopInput, true);
    window.removeEventListener("keydown", handleKeyDown);
    window.removeEventListener("keyup", handleKeyUp);
    stopGestures();
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    unlistenBackend?.();
    unlistenBackend = null;
  };
}

export function setBackendController(connected: boolean): void {
  backendControllerConnected = connected;
}

export function setInputSuspended(isSuspended: boolean): void {
  suspended = isSuspended;
  if (suspended) {
    clearDirectionRepeat();
    browserPressed.clear();
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
  } else if (rafId === null && typeof window !== "undefined") {
    rafId = requestAnimationFrame(pollBrowserGamepad);
  }
}
