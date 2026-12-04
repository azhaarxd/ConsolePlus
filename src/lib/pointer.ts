// Mouse and touch on top of the console's focus navigation. Each gesture becomes the
// controller button it stands for, so every screen gets it without its own handling.
//
// - Touch: a tap selects (the focusable's own click); a swipe steps focus the way the content
//   would move, unless the surface under the finger scrolls natively that way; a long press
//   is Options for what's under the finger.
// - Mouse: hover focuses and a click selects (focus.svelte.ts); right click is Options; the
//   Back button is Circle; the wheel steps focus where nothing scrolls natively.

import { focusManager } from "./focus.svelte";
import type { ControllerButton } from "./types";

type Emit = (button: ControllerButton) => void;

const SLOP = 12;
const SWIPE_MIN = 48;
const SWIPE_STEP = 140;
const MAX_STEPS = 6;
const LONG_PRESS_MS = 550;
const WHEEL_STEP_MS = 140;
/** After a swipe or long press, the click the browser may still send is not a tap. */
const CLICK_GUARD_MS = 450;

type Direction = "up" | "down" | "left" | "right";

/** Whether an element under `target` would scroll natively along `axis` toward the end
 *  (`toward` > 0) or the start (< 0), so a gesture there belongs to the page. */
export function scrollsNatively(target: EventTarget | null, axis: "x" | "y", toward: number): boolean {
  for (let el = target instanceof Element ? target : null; el && el !== document.body; el = el.parentElement) {
    const style = getComputedStyle(el);
    const overflow = axis === "x" ? style.overflowX : style.overflowY;
    if (overflow !== "auto" && overflow !== "scroll") continue;
    const max = axis === "x" ? el.scrollWidth - el.clientWidth : el.scrollHeight - el.clientHeight;
    if (max <= 1) continue;
    const position = axis === "x" ? el.scrollLeft : el.scrollTop;
    if (toward > 0 ? position < max - 1 : position > 0) return true;
  }
  return false;
}

/** The button a swipe stands for and how many steps: content follows the finger, so
 *  swiping left brings in what's to the right. Null for a tap. */
export function swipe(dx: number, dy: number): { button: Direction; steps: number } | null {
  const horizontal = Math.abs(dx) > Math.abs(dy);
  const distance = horizontal ? Math.abs(dx) : Math.abs(dy);
  if (distance < SWIPE_MIN) return null;
  const button: Direction = horizontal ? (dx < 0 ? "right" : "left") : dy < 0 ? "down" : "up";
  return { button, steps: Math.min(MAX_STEPS, Math.max(1, Math.round(distance / SWIPE_STEP))) };
}

function focusUnder(target: EventTarget | null): void {
  const node = target instanceof Element ? target.closest<HTMLElement>("[data-focus-id]") : null;
  if (node?.dataset.focusId) focusManager.focus(node.dataset.focusId, { playSound: false, scroll: false });
}

export function initPointerGestures(emit: Emit, onInput: () => void): () => void {
  let touch: { x: number; y: number; target: EventTarget | null; timer: number; long: boolean } | null = null;
  let guardUntil = 0;
  let lastWheel = 0;

  const reset = () => {
    if (touch) clearTimeout(touch.timer);
    touch = null;
  };

  const touchstart = (event: TouchEvent) => {
    if (event.touches.length !== 1) return reset();
    onInput();
    const point = event.touches[0];
    reset();
    const target = event.target;
    const timer = window.setTimeout(() => {
      if (!touch) return;
      touch.long = true;
      guardUntil = performance.now() + CLICK_GUARD_MS + LONG_PRESS_MS;
      focusUnder(target);
      emit("options");
    }, LONG_PRESS_MS);
    touch = { x: point.clientX, y: point.clientY, target, timer, long: false };
  };

  const touchmove = (event: TouchEvent) => {
    const point = event.touches[0];
    if (touch && point && Math.hypot(point.clientX - touch.x, point.clientY - touch.y) > SLOP) {
      clearTimeout(touch.timer);
    }
  };

  const touchend = (event: TouchEvent) => {
    const start = touch;
    const point = event.changedTouches[0];
    reset();
    if (!start || !point || start.long) return;
    const gesture = swipe(point.clientX - start.x, point.clientY - start.y);
    if (!gesture) return;
    guardUntil = performance.now() + CLICK_GUARD_MS;
    const axis = gesture.button === "left" || gesture.button === "right" ? "x" : "y";
    const toward = gesture.button === "right" || gesture.button === "down" ? 1 : -1;
    if (scrollsNatively(start.target, axis, toward)) return;
    for (let step = 0; step < gesture.steps; step++) emit(gesture.button);
  };

  const click = (event: MouseEvent) => {
    if (performance.now() < guardUntil) {
      event.stopPropagation();
      event.preventDefault();
    }
  };

  const contextmenu = (event: MouseEvent) => {
    // No browser menu in the console. A touch long press arrives here too; the timer
    // above has already sent Options for it.
    event.preventDefault();
    if (touch || performance.now() < guardUntil) return;
    onInput();
    focusUnder(event.target);
    emit("options");
  };

  const mouseup = (event: MouseEvent) => {
    if (event.button !== 3) return;
    event.preventDefault();
    onInput();
    emit("circle");
  };

  const wheel = (event: WheelEvent) => {
    const horizontal = Math.abs(event.deltaX) > Math.abs(event.deltaY) || event.shiftKey;
    const delta = horizontal ? event.deltaX || event.deltaY : event.deltaY;
    if (Math.abs(delta) < 1) return;
    if (scrollsNatively(event.target, horizontal ? "x" : "y", Math.sign(delta))) return;
    const now = performance.now();
    if (now - lastWheel < WHEEL_STEP_MS) return;
    lastWheel = now;
    onInput();
    emit(horizontal ? (delta > 0 ? "right" : "left") : delta > 0 ? "down" : "up");
  };

  window.addEventListener("touchstart", touchstart, { passive: true });
  window.addEventListener("touchmove", touchmove, { passive: true });
  window.addEventListener("touchend", touchend, { passive: true });
  window.addEventListener("touchcancel", reset, { passive: true });
  window.addEventListener("click", click, true);
  window.addEventListener("contextmenu", contextmenu);
  window.addEventListener("mouseup", mouseup);
  window.addEventListener("wheel", wheel, { passive: true });
  return () => {
    reset();
    window.removeEventListener("touchstart", touchstart);
    window.removeEventListener("touchmove", touchmove);
    window.removeEventListener("touchend", touchend);
    window.removeEventListener("touchcancel", reset);
    window.removeEventListener("click", click, true);
    window.removeEventListener("contextmenu", contextmenu);
    window.removeEventListener("mouseup", mouseup);
    window.removeEventListener("wheel", wheel);
  };
}
