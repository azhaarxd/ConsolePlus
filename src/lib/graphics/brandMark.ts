// The Console+ mark: a "C" ring open to the right with a "+" set into its opening.
// Drawn as two stroked paths in a 100 × 100 box (y down), so it scales cleanly anywhere:
// SVG (BrandMark.svelte), canvas (driveScene.ts) and QML (the SDDM greeter).
export const BRAND_MARK_SIZE = 100;
/** The ring: from its upper-right end round the left side to its lower-right end. */
export const BRAND_MARK_RING = "M 66.63 27.37 A 32 32 0 1 0 66.63 72.63";
export const BRAND_MARK_RING_WIDTH = 11;
/** The plus sign in the ring's opening. */
export const BRAND_MARK_PLUS = "M 76 37 V 63 M 63 50 H 89";
export const BRAND_MARK_PLUS_WIDTH = 9;

/** Draws the mark centred at (x, y) with the given width on a 2D canvas. */
export function drawBrandMark(ctx: CanvasRenderingContext2D, x: number, y: number, width: number) {
  const scale = width / BRAND_MARK_SIZE;
  ctx.save();
  ctx.translate(x - width / 2, y - width / 2);
  ctx.scale(scale, scale);
  ctx.lineCap = "round";
  ctx.lineWidth = BRAND_MARK_RING_WIDTH;
  ctx.stroke(new Path2D(BRAND_MARK_RING));
  ctx.lineWidth = BRAND_MARK_PLUS_WIDTH;
  ctx.stroke(new Path2D(BRAND_MARK_PLUS));
  ctx.restore();
}
