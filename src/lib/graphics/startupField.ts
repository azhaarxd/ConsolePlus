import motes from "./startupMotes.json";
import { lightPainter, resizeLightMap } from "./systemLight";

const cell = 42;
const tones = [[1, 1, 1], [.94, .96, 1], [1, .95, .83], [1, .83, .64], [1, .66, .46], [.83, .86, 1], [1, .81, .77]];
const softness = [.10, .24, .48];
const tau = Math.PI * 2;

// Draw the optical aperture once at several tints and focal distances. Every mote
// uses one of these small lenses, independently of its position and its movement.
function drawApertures() {
  const canvas = document.createElement("canvas");
  canvas.width = cell * tones.length;
  canvas.height = cell * softness.length;
  const ctx = canvas.getContext("2d")!;
  const image = ctx.createImageData(canvas.width, canvas.height);
  for (const [tone, rgb] of tones.entries()) {
    for (const [focus, blur] of softness.entries()) {
      for (let y = 0; y < cell; y++) {
        for (let x = 0; x < cell; x++) {
          const dx = (x + .5 - cell / 2) / (cell / 3.2);
          const dy = (y + .5 - cell / 2) / (cell / 3.2);
          const angle = Math.atan2(dy, dx) + Math.PI;
          const edge = Math.cos(Math.PI / 8) / Math.cos((angle % (tau / 8)) - Math.PI / 8);
          const distance = Math.hypot(dx, dy) / edge;
          const fade = Math.max(0, Math.min(1, (.99 + blur - distance) / (2 * blur)));
          const index = ((y + focus * cell) * canvas.width + x + tone * cell) * 4;
          image.data[index] = rgb[0] * 255;
          image.data[index + 1] = rgb[1] * 255;
          image.data[index + 2] = rgb[2] * 255;
          image.data[index + 3] = 255 * fade * fade * (3 - 2 * fade);
        }
      }
    }
  }
  ctx.putImageData(image, 0, 0);
  return canvas;
}

function noise(key: number) {
  const n = Math.sin(key * 127.1 + 311.7) * 43758.5453;
  return n - Math.floor(n);
}

// The table describes a single cloud in 1280 × 720 coordinates. Columns are x, y,
// aperture radius, peak light, green/red %, blue/red %, and drift in pixels/second.
const cloud = motes.map(([x, y, radius, peak, green, blue, vx, vy, emerging], i) => {
  const max = Math.max(100, green, blue);
  const tint = [100 / max, green / max, blue / max];
  const error = (candidate: number[]) => candidate.reduce((sum, c, j) => sum + (c - tint[j]) ** 2, 0);
  const tone = tones.reduce((best, rgb, j) => error(rgb) < error(tones[best]) ? j : best, 0);
  const focus = radius < 1.7 ? 0 : radius < 5 && noise(i + 9) > .28 ? 1 : 2;
  return { x, y, radius, emerging, gain: peak / 255, vx, vy, tone, focus,
    phase: tau * noise(i), rate: .34 + noise(i + 33) * .94, drift: 1.2 + radius * .22,
    flare: noise(i + 5) > .79 ? .16 + noise(i + 7) * .39 : .0 };
});

export function startField(light: HTMLCanvasElement, particles: HTMLCanvasElement, still: boolean) {
  const context = particles.getContext("2d");
  if (!context) return;
  const ctx: CanvasRenderingContext2D = context;
  const aperture = drawApertures();
  let paint: ReturnType<typeof lightPainter> | undefined;
  let sceneWidth = 1280;
  let sceneHeight = 720;
  let frame = 0;
  let previous = 0;
  let age = 0;
  let paintedAt = -1;

  function draw(time: number) {
    // Integrate visible display time. A sleeping monitor never advances the simulation by hours.
    if (previous) age += Math.min(.08, (time - previous) / 1000);
    previous = time;
    if (paint && age - paintedAt >= .105) {
      paint(1 - Math.cos(age * .69));
      paintedAt = age;
    }
    ctx.clearRect(0, 0, sceneWidth, sceneHeight);
    ctx.globalCompositeOperation = "lighter";
    const t = age - .6;
    for (const m of cloud) {
      const wave = Math.sin(t * m.rate + m.phase) - Math.sin(m.phase);
      const driftRate = .12 + m.rate * .065;
      const sway = Math.sin(t * driftRate) / driftRate;
      const x = m.x * (sceneWidth / 1280) + m.vx * sway + m.drift * wave;
      const y = m.y * (sceneHeight / 720) + m.vy * sway + m.drift * (Math.cos(t * m.rate * .54 + m.phase) - Math.cos(m.phase));
      const flash = Math.max(0, Math.cos(t * .71 + m.phase * 3)) ** 24;
      const envelope = m.emerging ? (.5 - .5 * Math.cos(t * (.95 + m.rate * .24))) ** 1.5 : 1;
      const gain = m.gain * 1.08 * Math.exp(.70 * wave) + m.flare * flash;
      ctx.globalAlpha = Math.min(1, gain * envelope);
      const size = m.radius * 3.5 * (1 + .065 * wave);
      ctx.drawImage(aperture, m.tone * cell, m.focus * cell, cell, cell, x - size / 2, y - size / 2, size, size);
    }
    ctx.globalAlpha = 1;
    if (!still) frame = requestAnimationFrame(draw);
  }

  function resize() {
    const width = window.innerWidth, height = window.innerHeight;
    if (!width || !height) return;
    cancelAnimationFrame(frame);
    if (resizeLightMap(light, width, height, 272) || !paint) paint = lightPainter(light);
    const density = Math.min(window.devicePixelRatio, 1920 / Math.max(width, height));
    particles.width = Math.max(1, Math.round(width * density));
    particles.height = Math.max(1, Math.round(height * density));
    const scale = Math.min(particles.width / 1280, particles.height / 720);
    sceneWidth = particles.width / scale;
    sceneHeight = particles.height / scale;
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    paintedAt = -1;
    draw(performance.now());
  }
  resize();
  window.addEventListener("resize", resize);
  return () => {
    cancelAnimationFrame(frame);
    window.removeEventListener("resize", resize);
  };
}
