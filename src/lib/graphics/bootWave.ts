// The startup wave: ribbons of light behind the intro, the wake screen and profile selection.
// Each ribbon is a bundle of thin lines that share a flowing centre line and twist
// around it, so the bundle pinches and fans out as it moves. A highlight travels along
// the lines, and a few motes twinkle near the ribbon. One instance runs for the whole
// startup (see SystemBackdrop), so the background never cuts between screens.
import type { RGB, WakePalette } from "./wakePalettes";

const TAU = Math.PI * 2;
const clamp01 = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const smooth = (x: number) => x * x * (3 - 2 * x);

interface Ribbon {
  y: number; // centre height, fraction of the screen
  amp: number; // wave height, fraction of the screen
  twist: number; // how far the lines fan out, fraction of the screen
  lines: number;
  alpha: number;
  speed: number;
  phase: number;
}

const RIBBONS: Ribbon[] = [
  { y: 0.6, amp: 0.07, twist: 0.05, lines: 26, alpha: 0.3, speed: 0.34, phase: 0 },
  { y: 0.65, amp: 0.05, twist: 0.034, lines: 14, alpha: 0.15, speed: -0.24, phase: 2.1 },
];

interface Mote {
  u: number;
  offset: number;
  drift: number;
  size: number;
  rate: number;
  phase: number;
}

function ribbonY(r: Ribbon, u: number, t: number, lane: number, h: number): number {
  const a = r.phase;
  const centre =
    r.y * h +
    r.amp * h * (Math.sin(u * TAU * 0.9 + t * r.speed + a) + 0.45 * Math.sin(u * TAU * 1.7 - t * r.speed * 1.3 + a * 1.7));
  const fan = r.twist * h * Math.sin(u * TAU * 1.15 + t * r.speed * 0.8 + a * 0.6);
  return centre + fan * (lane - 0.5) * 2 + 0.0035 * h * Math.sin(u * TAU * 3 + lane * 9 + t * 0.6);
}

function tracePath(ctx: CanvasRenderingContext2D, r: Ribbon, t: number, lane: number, w: number, h: number, step: number) {
  ctx.beginPath();
  for (let x = -step; x <= w + step; x += step) {
    const y = ribbonY(r, x / w, t, lane, h);
    if (x === -step) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
}

function rgba([r, g, b]: RGB, a: number) {
  return `rgba(${r}, ${g}, ${b}, ${Math.max(0, a).toFixed(4)})`;
}

export type WaveOptions = {
  palette: WakePalette;
  /** Draw a single frame (reduced or no effects) instead of animating. */
  still?: boolean;
  /** Fade the ribbons in as the intro starts. Otherwise they are fully shown at once. */
  reveal?: boolean;
};

export type WaveHandle = {
  stop(): void;
  /** Blends to a new palette over about half a second. */
  setPalette(palette: WakePalette): void;
};

const SETTLED_TIME = 6; // seconds; the intro is over, so the wave can run at a lower frame rate
const SETTLED_FRAME_MS = 1000 / 30;
const PALETTE_BLEND_S = 0.6;

const mix = (a: RGB, b: RGB, k: number): RGB => [
  Math.round(a[0] + (b[0] - a[0]) * k),
  Math.round(a[1] + (b[1] - a[1]) * k),
  Math.round(a[2] + (b[2] - a[2]) * k),
];

type Colours = { ribbons: [RGB, RGB]; highlight: RGB; moteCore: RGB; moteHalo: RGB };
const coloursOf = (p: WakePalette): Colours => ({
  ribbons: [p.ribbons[0], p.ribbons[1]],
  highlight: p.highlight,
  moteCore: p.moteCore,
  moteHalo: p.moteHalo,
});
const blend = (a: Colours, b: Colours, k: number): Colours => ({
  ribbons: [mix(a.ribbons[0], b.ribbons[0], k), mix(a.ribbons[1], b.ribbons[1], k)],
  highlight: mix(a.highlight, b.highlight, k),
  moteCore: mix(a.moteCore, b.moteCore, k),
  moteHalo: mix(a.moteHalo, b.moteHalo, k),
});

/** Starts drawing the wave into `canvas`. */
export function startWave(canvas: HTMLCanvasElement, options: WaveOptions): WaveHandle {
  const ctx = canvas.getContext("2d");
  if (!ctx) return { stop() {}, setPalette() {} };
  const still = Boolean(options.still);

  const motes: Mote[] = Array.from({ length: 38 }, (_, i) => {
    const n = (k: number) => {
      const s = Math.sin((i + 1) * 12.9898 + k * 78.233) * 43758.5453;
      return s - Math.floor(s);
    };
    return { u: n(1), offset: (n(2) - 0.5) * 0.16, drift: 0.004 + n(3) * 0.012, size: 0.6 + n(4) * 1.6, rate: 0.6 + n(5) * 1.4, phase: n(6) * TAU };
  });

  let raf = 0;
  let start = 0;
  let lastDrawn = 0;
  let stopped = false;
  // Without the intro, start the clock as if the reveal had already played.
  const offset = options.reveal && !still ? 0 : SETTLED_TIME;
  let from = coloursOf(options.palette);
  let to = from;
  let blendStart = -Infinity;

  const draw = (t: number) => {
    const k = clamp01((t - blendStart) / PALETTE_BLEND_S);
    const colours = k >= 1 ? to : blend(from, to, smooth(k));

    // Measure the on-screen size: the console surface is scaled with a CSS transform.
    const dpr = Math.min(window.devicePixelRatio || 1, 1.25);
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(1, Math.round(rect.width * dpr));
    const h = Math.max(1, Math.round(rect.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }

    const reveal = smooth(clamp01((t - 0.1) / 1.6));
    ctx.globalCompositeOperation = "source-over";
    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    const step = Math.max(8, Math.round(w / 170));

    RIBBONS.forEach((r, index) => {
      const color = colours.ribbons[index] ?? colours.ribbons[0];
      const strength = (r.alpha / 0.2) * reveal;

      // Soft glow around the ribbon's centre line.
      for (const [width, alpha] of [[0.12, 0.02], [0.055, 0.035], [0.02, 0.06]] as const) {
        tracePath(ctx, r, t, 0.5, w, h, step);
        ctx.lineWidth = width * h;
        ctx.strokeStyle = rgba(color, alpha * strength);
        ctx.stroke();
      }

      // The lines themselves, fading out towards the screen edges.
      const base = ctx.createLinearGradient(0, 0, w, 0);
      base.addColorStop(0, rgba(color, 0));
      base.addColorStop(0.18, rgba(color, r.alpha * 0.55 * reveal));
      base.addColorStop(0.5, rgba(color, r.alpha * 0.8 * reveal));
      base.addColorStop(0.82, rgba(color, r.alpha * 0.55 * reveal));
      base.addColorStop(1, rgba(color, 0));

      // A bright highlight travelling along the ribbon.
      const sweep = ((t * 0.2 + r.phase * 0.13) % 1.5) - 0.25;
      const shine = ctx.createLinearGradient(0, 0, w, 0);
      shine.addColorStop(clamp01(sweep - 0.14), rgba(colours.highlight, 0));
      shine.addColorStop(clamp01(sweep), rgba(colours.highlight, r.alpha * 1.4 * reveal));
      shine.addColorStop(clamp01(sweep + 0.14), rgba(colours.highlight, 0));

      ctx.lineWidth = Math.max(1, dpr * 0.9);
      for (let lineIndex = 0; lineIndex < r.lines; lineIndex++) {
        const lane = r.lines === 1 ? 0.5 : lineIndex / (r.lines - 1);
        tracePath(ctx, r, t, lane, w, h, step);
        ctx.strokeStyle = base;
        ctx.stroke();
        ctx.strokeStyle = shine;
        ctx.stroke();
      }
    });

    // Twinkling motes drifting along the main ribbon.
    const main = RIBBONS[0];
    for (const m of motes) {
      const u = (m.u + t * m.drift) % 1;
      const x = u * w;
      const y = ribbonY(main, u, t, 0.5, h) + m.offset * h;
      const twinkle = Math.pow(0.5 + 0.5 * Math.sin(t * m.rate + m.phase), 3);
      const edge = Math.sin(Math.PI * u);
      const a = twinkle * edge * reveal * 0.85;
      if (a < 0.01) continue;
      const radius = m.size * dpr * 3;
      const glow = ctx.createRadialGradient(x, y, 0, x, y, radius);
      glow.addColorStop(0, rgba(colours.moteCore, a));
      glow.addColorStop(0.35, rgba(colours.moteHalo, a * 0.35));
      glow.addColorStop(1, rgba(colours.moteHalo, 0));
      ctx.fillStyle = glow;
      ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
    }
  };

  const clock = (now: number) => (now - start) / 1000 + offset;

  const frame = (now: number) => {
    if (stopped) return;
    if (!start) start = now;
    const t = clock(now);
    // After the intro the wave moves slowly, so 30 frames a second is enough.
    if (t < SETTLED_TIME || now - lastDrawn >= SETTLED_FRAME_MS - 1) {
      lastDrawn = now;
      draw(t);
    }
    raf = requestAnimationFrame(frame);
  };

  const redrawStill = () => {
    // A still frame keeps a fixed moment of the wave and redraws only when needed.
    draw(SETTLED_TIME + 2.4);
  };

  const onResize = () => {
    if (still) redrawStill();
  };

  if (still) {
    redrawStill();
    window.addEventListener("resize", onResize);
  } else {
    raf = requestAnimationFrame(frame);
  }

  return {
    stop() {
      stopped = true;
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", onResize);
    },
    setPalette(palette: WakePalette) {
      const next = coloursOf(palette);
      if (JSON.stringify(next) === JSON.stringify(to)) return;
      if (still) {
        from = to = next;
        redrawStill();
        return;
      }
      const t = start ? clock(performance.now()) : offset;
      const k = clamp01((t - blendStart) / PALETTE_BLEND_S);
      from = k >= 1 ? to : blend(from, to, smooth(k));
      to = next;
      blendStart = t;
    },
  };
}
