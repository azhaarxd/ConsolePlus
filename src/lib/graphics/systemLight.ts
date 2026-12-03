// The wall has three overhead shafts, a broad reflection and a low pool of light.
// Coordinates are measured on the 16:9 reference surface. Radiance is in sRGB code values.
type RGB = readonly [number, number, number];
type Wash = { x: number; y: number; width: number; height: number; color: RGB };
type Beam = { x: number; slope: number; width: number; spread: number; falloff: number; color: RGB };

const wall: Wash[] = [
  { x: .199, y: 1.35, width: .54, height: 1.345, color: [30.5, 30.4, 22.7] },
  { x: .198, y: 1.35, width: .512, height: 1.177, color: [33.9, 32.8, 24.4] },
  { x: .121, y: 1.35, width: .591, height: 1.296, color: [34, 33.2, 24.8] },
  { x: .233, y: 1.35, width: .431, height: .809, color: [41.6, 38.9, 30.4] },
];
const floor: Wash[] = [
  { x: .150, y: .883, width: .211, height: .078, color: [31.9, 32.7, 33.8] },
  { x: .156, y: .875, width: .184, height: .075, color: [30.4, 32.7, 33.8] },
  { x: .157, y: .875, width: .196, height: .075, color: [28.3, 32.1, 32.3] },
  { x: .166, y: .872, width: .189, height: .064, color: [21.4, 26.1, 28.9] },
];
const shafts: Beam[][] = [
  [{ x: .249, slope: .241, width: .066, spread: .22, falloff: 1.4, color: [17.1, 15.7, 12.3] },
   { x: .194, slope: .304, width: .089, spread: .200, falloff: 1.4, color: [25.9, 23.9, 19.2] },
   { x: .235, slope: .259, width: .070, spread: .209, falloff: 1.4, color: [34.6, 30.1, 25] },
   { x: .250, slope: .115, width: .16, spread: .043, falloff: 1.4, color: [15, 15.2, 11] }],
  [{ x: .131, slope: .093, width: .035, spread: .132, falloff: 2.208, color: [66.4, 54.6, 48] },
   { x: .126, slope: .089, width: .040, spread: .128, falloff: 2.989, color: [86.9, 69.8, 64] },
   { x: .122, slope: .100, width: .046, spread: .126, falloff: 3.337, color: [82.6, 67.4, 60.2] },
   { x: .152, slope: .136, width: .053, spread: .170, falloff: 3.561, color: [120.5, 97.2, 88.1] }],
  [{ x: .155, slope: .046, width: .054, spread: .307, falloff: 8.303, color: [56.4, 45.2, 40.1] },
   { x: .198, slope: .516, width: .056, spread: .094, falloff: 6.259, color: [48.3, 37.1, 33.9] },
   { x: .183, slope: .322, width: .045, spread: .003, falloff: 7.440, color: [48, 38, 35.7] },
   { x: .250, slope: .573, width: .030, spread: .092, falloff: 3.164, color: [38, 28.8, 25.1] }],
];

const shadows: RGB[] = [[8, 7.4, 22], [9.1, 8.5, 22.8], [7.6, 7.1, 21.6], [12.1, 11.9, 25.1]];
const response = Float32Array.from({ length: 2049 }, (_, i) => Math.exp(-.5 * (i / 320) ** 2));
function bell(distance: number) {
  return response[Math.min(2048, Math.round(Math.abs(distance) * 320))];
}
function mix(a: number, b: number, t: number) { return a + (b - a) * t; }
function color(a: RGB, b: RGB, t: number): RGB {
  return [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
}

export function lightPainter(canvas: HTMLCanvasElement) {
  const context = canvas.getContext("2d", { alpha: false });
  if (!context) return () => {};
  const { width, height } = canvas;
  const referenceWidth = Math.min(width, height * 16 / 9);
  const referenceHeight = referenceWidth * 9 / 16;
  const leftMargin = (width - referenceWidth) / 2;
  const floorOffset = (height - referenceHeight) / referenceHeight;
  const xPositions = Float32Array.from({ length: width }, (_, col) =>
    (col + .5 - leftMargin) / referenceWidth);
  const buffer = context.createImageData(width, height);
  const pixels = buffer.data;
  const dither = new Float32Array(width * height);
  let seed = 19;
  for (let i = 0; i < dither.length; i++) {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    dither[i] = seed / 4294967296 - .5;
  }

  // The first three positions describe the swinging light. The fourth is the still menu lighting.
  return (position: number) => {
    const left = Math.min(2, Math.floor(position));
    const blend = position - left;
    const base = color(shadows[left], shadows[left + 1], blend);
    const washes = [wall, floor].map(path => {
      const a = path[left], b = path[left + 1];
      return {
        x: mix(a.x, b.x, blend), y: mix(a.y, b.y, blend),
        width: mix(a.width, b.width, blend), height: mix(a.height, b.height, blend),
        color: color(a.color, b.color, blend),
      };
    });
    const beams = shafts.map(path => {
      const a = path[left], b = path[left + 1];
      return {
        x: mix(a.x, b.x, blend), slope: mix(a.slope, b.slope, blend),
        width: mix(a.width, b.width, blend), spread: mix(a.spread, b.spread, blend),
        falloff: mix(a.falloff, b.falloff, blend), color: color(a.color, b.color, blend),
      };
    });
    const washX = washes.map(wash => xPositions.map(x => bell((x - wash.x) / wash.width)));
    let offset = 0;
    for (let row = 0; row < height; row++) {
      // The lamp hangs from the top edge. Its reflection follows the floor at the bottom.
      const y = (row + .5) / referenceHeight;
      const wallY = bell((y - floorOffset - washes[0].y) / washes[0].height);
      const floorY = bell((y - floorOffset - washes[1].y) / washes[1].height);
      const sources = beams.map(beam => ({
        x: beam.x + y * beam.slope, inverseWidth: 1 / (beam.width + y * beam.spread),
        gain: Math.exp(-y * beam.falloff), color: beam.color,
      }));
      for (let col = 0; col < width; col++, offset += 4) {
        const x = xPositions[col];
        const w = wallY * washX[0][col], f = floorY * washX[1][col];
        const noise = dither[offset >> 2];
        let r = base[0] + w * washes[0].color[0] + f * washes[1].color[0] + noise;
        let g = base[1] + w * washes[0].color[1] + f * washes[1].color[1] + noise;
        let b = base[2] + w * washes[0].color[2] + f * washes[1].color[2] + noise;
        for (const source of sources) {
          const light = source.gain * bell((x - source.x) * source.inverseWidth);
          r += light * source.color[0]; g += light * source.color[1]; b += light * source.color[2];
        }
        pixels[offset] = r; pixels[offset + 1] = g; pixels[offset + 2] = b; pixels[offset + 3] = 255;
      }
    }
    context.putImageData(buffer, 0, 0);
  };
}

export function resizeLightMap(canvas: HTMLCanvasElement, width: number, height: number, samples: number) {
  if (width <= 0 || height <= 0) return false;
  const scale = samples / Math.max(width, height);
  const mapWidth = Math.max(1, Math.round(width * scale));
  const mapHeight = Math.max(1, Math.round(height * scale));
  if (canvas.width === mapWidth && canvas.height === mapHeight) return false;
  canvas.width = mapWidth;
  canvas.height = mapHeight;
  return true;
}

// System menus share the settled lamp geometry with the wake screen.
export function paintSystemWall(canvas: HTMLCanvasElement, width: number, height: number) {
  if (!resizeLightMap(canvas, width, height, 448)) return;
  lightPainter(canvas)(3);
  document.documentElement.style.setProperty("--system-wall", `#15151d url("${canvas.toDataURL()}") center / cover`);
}
