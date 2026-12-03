// The external-drive scene: the user's ASUS V16 / Vivobook 16 laptop (right), their
// 2.5" 7 mm SATA hard disk inside its clear polycarbonate USB 3.0 enclosure (left),
// and the matte-black USB 3.0 Micro-B to USB-A cable between them.
//
// Dimensional provenance (spec sheets vs. reference-photo measurements):
// - Laptop (ASUS V16 / Vivobook 16 V3607VU):
//   * Spec sheet: 357.0 × 250.7 × 18.0–22.0 mm overall; 16.0" 16:10 WUXGA (1920×1200)
//     active display area 344.6 × 215.4 mm; left-side ports from rear to front:
//     DC-in (rectangular), HDMI 2.1, USB 3.2 Type-C, USB 3.2 Type-A, 3.5 mm audio.
//   * Measured from photos 05–08: 18.5 mm side deck margins (320 × 108 mm keyboard well),
//     25 mm rear deck margin, two 15 mm hinge barrels inset 35 mm from sides, 6.2 mm side
//     bezels / 9.5 mm top bezel / 19.5 mm bottom chin, 138 × 91 mm touchpad centred under
//     the letter block (-16 mm left of deck centre), two 19 × 19 mm palm-rest stickers,
//     3-column numpad with top-right power key, half-height inverted-T arrows, and frosted
//     translucent WASD + arrow keycaps with cyan/turquoise backlight.
// - 2.5" SATA HDD (WD5000LPCX, 7 mm slim):
//   * Spec sheet & SFF-8201 / SFF-8482 standards: 100.20 × 69.85 × 7.00 mm body;
//     38.5 mm combined SATA 7-pin data + 15-pin power connector span.
//   * Measured from photos 01 & 02: bare-metal spindle cutout Ø28.0 mm centred at 62.5%
//     from the non-connector end, stepped white/silver label with cobalt-blue vertical
//     band from 72.6% to 95.6% along length, 6 Torx cover screws, underside green PCB
//     covering 72% of length with chamfered lower-left cutout and stamped metal shield.
// - Clear USB 3.0 enclosure & cable:
//   * Measured from photos 01–04 relative to the 100.20 × 69.85 mm disk: 126.0 × 79.5 ×
//     13.4 mm outer polycarbonate shell, ~1.9 mm wall thickness, 18.0 mm black JMS578-style
//     bridge PCB bay (45°-rotated QFN controller, two SMD cylindrical caps, LED + clear
//     light-pipe post), chamfered Micro-B overmold, and ~4.2 mm matte-black cable.
//   * USB-IF connector standard: USB 3.0 Micro-B tongue 12.25 × 2.5 mm (split two-lobe);
//     USB-A metal shell 12.0 × 4.5 mm with blue SuperSpeed tongue insert.
//   * Scene scale: 1 scene unit = 100 mm for the laptop (3.57 × 2.507 units). The drive
//     assembly keeps exact internal real-world millimetre ratios at 1.55× hero scale
//     (DRIVE_MM = 0.0155) so its internal details remain legible in both 1640×600 and
//     520×208 viewports.

import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { PS_LOGO, PS_LOGO_HEIGHT, PS_LOGO_WIDTH } from "./psLogo";

export type DriveSceneMode = "connect" | "running";

export interface DriveScene {
  /** The drive is now connected: plug the cable in. */
  connect(): void;
  dispose(): void;
}

const clamp01 = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const easeOut = (x: number) => 1 - Math.pow(1 - clamp01(x), 3);
const easeInOut = (x: number) => {
  const v = clamp01(x);
  return v < 0.5 ? 4 * v * v * v : 1 - Math.pow(-2 * v + 2, 3) / 2;
};
const span = (t: number, start: number, duration: number) => clamp01((t - start) / duration);

// Timeline of the "connect" intro, in seconds (kept identical to contract).
const DISK_IN = [0.2, 1.3] as const;
const LID_OPEN = [0.45, 1.5] as const;
const SCREEN_ON = [1.45, 0.6] as const;
const KEYS_ON = [1.7, 0.7] as const;
const CABLE_OUT = [1.85, 1.05] as const;
const WAITING_AT = CABLE_OUT[0] + CABLE_OUT[1];
const PLUG_IN = 0.55;

// Scale factors from millimetres to scene units.
const LAPTOP_MM = 0.01; // 100 mm = 1.00 scene unit (exact 1:100)
const DRIVE_MM = 0.0155; // exact internal mm proportions, 1.55× presentation scale

// Laptop dimensions (V3607VU spec + photo 05–08 measurements).
const BASE_W = 357.0 * LAPTOP_MM; // 3.570
const BASE_D = 250.7 * LAPTOP_MM; // 2.507
const BASE_H = 14.2 * LAPTOP_MM; // 0.142 main chassis slab
const FEET_H = 1.8 * LAPTOP_MM; // 0.018 rubber feet clearance
const DECK_Y = FEET_H + BASE_H; // 0.160 top surface of palm rest / deck
const WELL_W = 320.0 * LAPTOP_MM;
const WELL_D = 108.5 * LAPTOP_MM;
const WELL_DEPTH = 1.35 * LAPTOP_MM;
const WELL_Z = -BASE_D / 2 + 25.0 * LAPTOP_MM + WELL_D / 2; // 25 mm from rear
const PAD_W = 138.0 * LAPTOP_MM;
const PAD_D = 91.0 * LAPTOP_MM;
const PAD_X = -16.0 * LAPTOP_MM; // centred under letter block, not whole deck
const PAD_Z = WELL_Z + WELL_D / 2 + 12.5 * LAPTOP_MM + PAD_D / 2;

const LID_W = BASE_W;
const LID_D = 246.5 * LAPTOP_MM; // hinged just ahead of the rear edge
const LID_T = 5.2 * LAPTOP_MM;
const HINGE_Z = -BASE_D / 2 + 4.2 * LAPTOP_MM;
const HINGE_Y = DECK_Y + 0.6 * LAPTOP_MM;
const LID_OPEN_ANGLE = (112 * Math.PI) / 180; // ~1.955 rad (112°)
const SCREEN_W = 344.6 * LAPTOP_MM; // 16.0" 16:10 active panel width
const SCREEN_H = 215.4 * LAPTOP_MM; // 16.0" 16:10 active panel height

// Left-side port positions (rear to front: DC-in, HDMI, USB-C, USB-A, Audio).
const PORT_Y = FEET_H + BASE_H * 0.54;
const PORT_DC_Z = -0.86;
const PORT_HDMI_Z = -0.60;
const PORT_USBC_Z = -0.37;
const PORT_USBA_Z = -0.14; // aligned beside Caps/Shift as in photos 05 & 08
const PORT_AUDIO_Z = 0.09;

// USB-A plug anchor: x = 0 at the overmold front face so at PLUG_SEATED the shoulder sits
// just outside the chassis wall (-BASE_W / 2) while the metal tongue enters the open port.
const USBA_TONGUE_LEN = 12.0 * LAPTOP_MM;
const USBA_BODY_LEN = 24.5 * LAPTOP_MM;
const USBA_BOOT_LEN = 11.5 * LAPTOP_MM;
const PLUG_TAIL = -(USBA_BODY_LEN + USBA_BOOT_LEN - 1.5 * LAPTOP_MM); // -0.345 along plug +X
const PLUG_SEATED = new THREE.Vector3(-BASE_W / 2 - 0.6 * LAPTOP_MM, PORT_Y, PORT_USBA_Z);
const PLUG_HOVER = new THREE.Vector3(-BASE_W / 2 - 0.56, PORT_Y + 0.045, PORT_USBA_Z + 0.05);

// Clear USB 3.0 enclosure + WD5000LPCX 2.5" 7 mm HDD (exact mm ratios × DRIVE_MM).
const CASE_L = 126.0 * DRIVE_MM; // 1.953
const CASE_W = 79.5 * DRIVE_MM; // 1.232
const CASE_H = 13.4 * DRIVE_MM; // 0.208
const WALL_T = 1.9 * DRIVE_MM; // 0.0294 polycarbonate wall thickness
const DISK_L = 100.2 * DRIVE_MM; // 1.553
const DISK_W = 69.85 * DRIVE_MM; // 1.083
const DISK_H = 7.0 * DRIVE_MM; // 0.1085
const BRIDGE_L = 18.2 * DRIVE_MM; // 0.282 black bridge PCB depth
const BRIDGE_W = 71.5 * DRIVE_MM; // 1.108 black bridge PCB width

// Inside the case: +X is the Micro-B / bridge-board short end, -X is the disk end.
const BRIDGE_X = CASE_L / 2 - WALL_T - BRIDGE_L / 2 - 0.8 * DRIVE_MM;
const SATA_SOCKET_X = BRIDGE_X - BRIDGE_L / 2 + 1.5 * DRIVE_MM;
const DISK_SEATED_X = SATA_SOCKET_X - DISK_L / 2 + 1.2 * DRIVE_MM;
const DISK_SEATED_Y = -0.3 * DRIVE_MM;
const DISK_TRAVEL = 2.15;
const MICRO_PORT_Y = -0.4 * DRIVE_MM;
const MICRO_TAIL = new THREE.Vector3(CASE_L / 2 + 31.5 * DRIVE_MM, MICRO_PORT_Y, 0);

// ---------------------------------------------------------------------------
// Geometry & 2D shape helpers
// ---------------------------------------------------------------------------

function makeRoundedRectShape(w: number, h: number, r: number, cx = 0, cy = 0): THREE.Shape {
  const s = new THREE.Shape();
  const x = cx - w / 2;
  const y = cy - h / 2;
  const cr = Math.min(r, w / 2 - 1e-4, h / 2 - 1e-4);
  s.moveTo(x + cr, y);
  s.lineTo(x + w - cr, y);
  s.quadraticCurveTo(x + w, y, x + w, y + cr);
  s.lineTo(x + w, y + h - cr);
  s.quadraticCurveTo(x + w, y + h, x + w - cr, y + h);
  s.lineTo(x + cr, y + h);
  s.quadraticCurveTo(x, y + h, x, y + h - cr);
  s.lineTo(x, y + cr);
  s.quadraticCurveTo(x, y, x + cr, y);
  return s;
}

function makeRoundedRectPath(w: number, h: number, r: number, cx = 0, cy = 0): THREE.Path {
  const p = new THREE.Path();
  const x = cx - w / 2;
  const y = cy - h / 2;
  const cr = Math.min(r, w / 2 - 1e-4, h / 2 - 1e-4);
  // Clockwise winding so ExtrudeGeometry treats this path cleanly as a hole.
  p.moveTo(x + cr, y);
  p.quadraticCurveTo(x, y, x, y + cr);
  p.lineTo(x, y + h - cr);
  p.quadraticCurveTo(x, y + h, x + cr, y + h);
  p.lineTo(x + w - cr, y + h);
  p.quadraticCurveTo(x + w, y + h, x + w, y + h - cr);
  p.lineTo(x + w, y + cr);
  p.quadraticCurveTo(x + w, y, x + w - cr, y);
  p.lineTo(x + cr, y);
  return p;
}

/** Unit beveled chiclet keycap (1 × H × 1 centred on X/Z, base at y = 0, top at y = H). */
function createKeycapGeometry(height: number): THREE.BufferGeometry {
  // Build a clean 3-ring tapered & beveled frustum prism for crisp specular highlights
  // at minimal triangle cost (~44 triangles per instanced keycap).
  const segCorner = 3;
  const corners = [
    [1, 1, 0],
    [-1, 1, Math.PI * 0.5],
    [-1, -1, Math.PI],
    [1, -1, Math.PI * 1.5],
  ] as const;

  const ringPoints = (halfW: number, radius: number): [number, number][] => {
    const pts: [number, number][] = [];
    const inner = Math.max(0.01, halfW - radius);
    for (const [sx, sz, startAngle] of corners) {
      for (let i = 0; i <= segCorner; i++) {
        const a = startAngle + (i / segCorner) * (Math.PI * 0.5);
        pts.push([sx * inner + Math.cos(a) * radius, sz * inner + Math.sin(a) * radius]);
      }
    }
    return pts;
  };

  const rings = [
    { y: 0, pts: ringPoints(0.5, 0.085) },
    { y: height * 0.76, pts: ringPoints(0.472, 0.082) },
    { y: height, pts: ringPoints(0.448, 0.078) },
  ];

  const n = rings[0].pts.length;
  const positions: number[] = [];
  const indices: number[] = [];

  for (const ring of rings) {
    for (const [px, pz] of ring.pts) {
      positions.push(px, ring.y, pz);
    }
  }
  const topCenterIdx = positions.length / 3;
  positions.push(0, height, 0);

  for (let r = 0; r < rings.length - 1; r++) {
    const a0 = r * n;
    const b0 = (r + 1) * n;
    for (let i = 0; i < n; i++) {
      const ni = (i + 1) % n;
      indices.push(a0 + i, a0 + ni, b0 + ni);
      indices.push(a0 + i, b0 + ni, b0 + i);
    }
  }
  const topRing = (rings.length - 1) * n;
  for (let i = 0; i < n; i++) {
    const ni = (i + 1) % n;
    indices.push(topCenterIdx, topRing + ni, topRing + i);
  }

  const geo = new THREE.BufferGeometry();
  geo.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geo.setIndex(indices);
  geo.computeVertexNormals();
  return geo;
}

/** USB 3.0 Micro-B two-lobe stepped connector profile (12.25 × 2.5 mm proportion). */
function makeMicroBShape(w: number, h: number): THREE.Shape {
  const s = new THREE.Shape();
  const hw = w / 2;
  const hh = h / 2;
  const notchX = -w * 0.06;
  // Upper flat edge, chamfered bottom corners, and central SuperSpeed step indent.
  s.moveTo(-hw + h * 0.18, hh);
  s.lineTo(hw - h * 0.18, hh);
  s.quadraticCurveTo(hw, hh, hw, hh * 0.35);
  s.lineTo(hw * 0.94, -hh * 0.75);
  s.quadraticCurveTo(hw * 0.88, -hh, hw * 0.72, -hh);
  s.lineTo(notchX + w * 0.055, -hh);
  s.lineTo(notchX + w * 0.025, -hh * 0.35);
  s.lineTo(notchX - w * 0.025, -hh * 0.35);
  s.lineTo(notchX - w * 0.055, -hh * 0.86);
  s.lineTo(-hw * 0.78, -hh * 0.86);
  s.quadraticCurveTo(-hw * 0.94, -hh * 0.86, -hw, -hh * 0.3);
  s.lineTo(-hw, hh * 0.35);
  s.quadraticCurveTo(-hw, hh, -hw + h * 0.18, hh);
  return s;
}

/** Chamfered octagonal Micro-B overmold housing profile (photo 04). */
function makeMicroBOvermoldShape(w: number, h: number): THREE.Shape {
  const s = new THREE.Shape();
  const hw = w / 2;
  const hh = h / 2;
  const cx = w * 0.14;
  const cy = h * 0.28;
  s.moveTo(-hw + cx, hh);
  s.lineTo(hw - cx, hh);
  s.lineTo(hw, hh - cy);
  s.lineTo(hw, -hh + cy);
  s.lineTo(hw - cx, -hh);
  s.lineTo(-hw + cx, -hh);
  s.lineTo(-hw, -hh + cy);
  s.lineTo(-hw, hh - cy);
  s.closePath();
  return s;
}

// ---------------------------------------------------------------------------
// Keyboard layout definition (exact ASUS V3607VU layout from photos 05 & 06)
// ---------------------------------------------------------------------------

interface KeySpec {
  x: number; // in key-unit coordinates from left of keyboard block
  z: number; // in key-unit coordinates from top of keyboard block
  w: number;
  h: number;
  label: string;
  sub?: string;
  translucent?: boolean;
  power?: boolean;
  homing?: boolean;
  capsLed?: boolean;
  icon?: "os" | "menu";
}

function buildV3607KeyboardSpecs(): { keys: KeySpec[]; totalU: number; totalV: number } {
  const keys: KeySpec[] = [];
  const mainW = 15.0;
  const numGap = 0.24;
  const numLeft = mainW + numGap;
  const nw = 0.88; // 3-column Vivobook/V16 numpad width per column
  const fnH = 0.56;
  const rowGap = 0.06;

  // Row 0: 16 function-row keys across 15.0u + 3 keys (*, /, Power) over numpad.
  const fnLabels: [string, string?][] = [
    ["Esc"],
    ["F1", "🔇"],
    ["F2", "🔉"],
    ["F3", "🔊"],
    ["F4", "☀"],
    ["F5", "☀"],
    ["F6", "⬜"],
    ["F7", "⧉"],
    ["F8", "☺"],
    ["F9", "🎤"],
    ["F10", "📷"],
    ["F11", "✂"],
    ["F12", "//"],
    ["Prt Sc"],
    ["Ins"],
    ["Del"],
  ];
  const fnW = mainW / fnLabels.length;
  fnLabels.forEach(([label, sub], i) => {
    keys.push({ x: i * fnW, z: 0, w: fnW, h: fnH, label, sub });
  });
  keys.push({ x: numLeft + 0 * nw, z: 0, w: nw, h: fnH, label: "*" });
  keys.push({ x: numLeft + 1 * nw, z: 0, w: nw, h: fnH, label: "/" });
  keys.push({ x: numLeft + 2 * nw, z: 0, w: nw, h: fnH, label: "⏻", power: true });

  let z = fnH + rowGap;

  // Row 1: Number row + (+, -, Num Lk)
  const r1: [string, string | undefined, number][] = [
    ["`", "~", 0.82],
    ["1", "!", 1],
    ["2", "@", 1],
    ["3", "#", 1],
    ["4", "$", 1],
    ["5", "%", 1],
    ["6", "^", 1],
    ["7", "&", 1],
    ["8", "*", 1],
    ["9", "(", 1],
    ["0", ")", 1],
    ["-", "_", 1],
    ["=", "+", 1],
    ["⟵", undefined, 2.18],
  ];
  let x = 0;
  for (const [label, sub, w] of r1) {
    keys.push({ x, z, w, h: 1, label, sub });
    x += w;
  }
  keys.push({ x: numLeft + 0 * nw, z, w: nw, h: 1, label: "+" });
  keys.push({ x: numLeft + 1 * nw, z, w: nw, h: 1, label: "−" });
  keys.push({ x: numLeft + 2 * nw, z, w: nw, h: 1, label: "Num Lk" });
  z += 1;

  // Row 2: QWERTY (W is frosted translucent) + (7, 8, 9)
  const r2: [string, string | undefined, number, boolean?][] = [
    ["Tab", undefined, 1.38],
    ["Q", undefined, 1],
    ["W", undefined, 1, true],
    ["E", undefined, 1],
    ["R", undefined, 1],
    ["T", undefined, 1],
    ["Y", undefined, 1],
    ["U", undefined, 1],
    ["I", undefined, 1],
    ["O", undefined, 1],
    ["P", undefined, 1],
    ["[", "{", 1],
    ["]", "}", 1],
    ["\\", "|", 1.62],
  ];
  x = 0;
  for (const [label, sub, w, tr] of r2) {
    keys.push({ x, z, w, h: 1, label, sub, translucent: tr });
    x += w;
  }
  keys.push({ x: numLeft + 0 * nw, z, w: nw, h: 1, label: "7", sub: "Home" });
  keys.push({ x: numLeft + 1 * nw, z, w: nw, h: 1, label: "8", sub: "▲" });
  keys.push({ x: numLeft + 2 * nw, z, w: nw, h: 1, label: "9", sub: "PgUp" });
  z += 1;

  // Row 3: Home row (A, S, D frosted translucent; F, J homing bars) + (4, 5, 6)
  const r3: [string, string | undefined, number, boolean?, boolean?, boolean?][] = [
    ["Caps", undefined, 1.68, false, false, true],
    ["A", undefined, 1, true],
    ["S", undefined, 1, true],
    ["D", undefined, 1, true],
    ["F", undefined, 1, false, true],
    ["G", undefined, 1],
    ["H", undefined, 1],
    ["J", undefined, 1, false, true],
    ["K", undefined, 1],
    ["L", undefined, 1],
    [";", ":", 1],
    ["'", '"', 1],
    ["Enter", undefined, 2.32],
  ];
  x = 0;
  for (const [label, sub, w, tr, hm, cl] of r3) {
    keys.push({ x, z, w, h: 1, label, sub, translucent: tr, homing: hm, capsLed: cl });
    x += w;
  }
  keys.push({ x: numLeft + 0 * nw, z, w: nw, h: 1, label: "4", sub: "◂" });
  keys.push({ x: numLeft + 1 * nw, z, w: nw, h: 1, label: "5", homing: true });
  keys.push({ x: numLeft + 2 * nw, z, w: nw, h: 1, label: "6", sub: "▸" });
  z += 1;

  // Row 4: Shift row + (1, 2, 3)
  const r4: [string, string | undefined, number][] = [
    ["Shift", undefined, 2.18],
    ["Z", undefined, 1],
    ["X", undefined, 1],
    ["C", undefined, 1],
    ["V", undefined, 1],
    ["B", undefined, 1],
    ["N", undefined, 1],
    ["M", undefined, 1],
    [",", "<", 1],
    [".", ">", 1],
    ["/", "?", 1],
    ["Shift", undefined, 2.82],
  ];
  x = 0;
  for (const [label, sub, w] of r4) {
    keys.push({ x, z, w, h: 1, label, sub });
    x += w;
  }
  keys.push({ x: numLeft + 0 * nw, z, w: nw, h: 1, label: "1", sub: "End" });
  keys.push({ x: numLeft + 1 * nw, z, w: nw, h: 1, label: "2", sub: "▾" });
  keys.push({ x: numLeft + 2 * nw, z, w: nw, h: 1, label: "3", sub: "PgDn" });
  z += 1;

  // Row 5: Bottom modifiers, Space, half-height inverted-T arrows (frosted translucent),
  // and numpad bottom row (0, ., Enter).
  const botH = 1.06;
  keys.push({ x: 0, z, w: 1.22, h: botH, label: "Ctrl" });
  keys.push({ x: 1.22, z, w: 1.0, h: botH, label: "Fn", sub: "Fn+Esc" });
  keys.push({ x: 2.22, z, w: 1.0, h: botH, label: "", icon: "os" });
  keys.push({ x: 3.22, z, w: 1.0, h: botH, label: "Alt" });
  keys.push({ x: 4.22, z, w: 5.38, h: botH, label: "" });
  keys.push({ x: 9.6, z, w: 1.0, h: botH, label: "Alt" });
  keys.push({ x: 10.6, z, w: 1.0, h: botH, label: "", icon: "menu" });

  const arrowW = 1.08;
  const arrowX = 11.76;
  const halfH = botH * 0.485;
  keys.push({ x: arrowX, z: z + botH - halfH, w: arrowW, h: halfH, label: "◂", translucent: true });
  keys.push({ x: arrowX + arrowW, z, w: arrowW, h: halfH, label: "▴", translucent: true });
  keys.push({ x: arrowX + arrowW, z: z + botH - halfH, w: arrowW, h: halfH, label: "▾", translucent: true });
  keys.push({ x: arrowX + 2 * arrowW, z: z + botH - halfH, w: arrowW, h: halfH, label: "▸", translucent: true });

  keys.push({ x: numLeft + 0 * nw, z, w: nw, h: botH, label: "0", sub: "Insert" });
  keys.push({ x: numLeft + 1 * nw, z, w: nw, h: botH, label: ".", sub: "Delete" });
  keys.push({ x: numLeft + 2 * nw, z, w: nw, h: botH, label: "Enter" });

  return { keys, totalU: numLeft + 3 * nw, totalV: z + botH };
}

// ---------------------------------------------------------------------------
// Procedural 2D canvas textures (all <= 2K, offline, brand-free)
// ---------------------------------------------------------------------------

function makeCanvasTexture(
  width: number,
  height: number,
  draw: (ctx: CanvasRenderingContext2D) => void,
  color = true
): THREE.CanvasTexture {
  const c = document.createElement("canvas");
  c.width = width;
  c.height = height;
  const ctx = c.getContext("2d");
  if (ctx) draw(ctx);
  const tex = new THREE.CanvasTexture(c);
  if (color) tex.colorSpace = THREE.SRGBColorSpace;
  return tex;
}

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, r);
}

/** Fine matte plastic micro-grain bump texture so dark charcoal reads tactile, not flat. */
function createMicroGrainTexture(): THREE.CanvasTexture {
  const size = 256;
  const tex = makeCanvasTexture(
    size,
    size,
    (ctx) => {
      const img = ctx.createImageData(size, size);
      const data = img.data;
      let seed = 0x5f3759df;
      for (let i = 0; i < data.length; i += 4) {
        seed = (seed * 1664525 + 1013904223) >>> 0;
        const v = 116 + ((seed >>> 24) & 31);
        data[i] = v;
        data[i + 1] = v;
        data[i + 2] = v;
        data[i + 3] = 255;
      }
      ctx.putImageData(img, 0, 0);
    },
    false
  );
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.RepeatWrapping;
  tex.repeat.set(16, 12);
  return tex;
}

/** Anisotropic brushed-aluminium bump/albedo detail map for the HDD metal cover. */
function createBrushedMetalBump(): THREE.CanvasTexture {
  const w = 512;
  const h = 256;
  return makeCanvasTexture(
    w,
    h,
    (ctx) => {
      ctx.fillStyle = "#808080";
      ctx.fillRect(0, 0, w, h);
      let s = 1337;
      for (let y = 0; y < h; y++) {
        s = (s * 1103515245 + 12345) >>> 0;
        const v = 112 + ((s >>> 20) & 31);
        ctx.fillStyle = `rgb(${v},${v},${v})`;
        ctx.fillRect(0, y, w, 1);
      }
    },
    false
  );
}

/** Keyboard top-cap legend atlas (albedo when glow=false, cyan emissive when glow=true). */
function drawKeyboardTopAtlas(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  keys: KeySpec[],
  totalU: number,
  totalV: number,
  glow: boolean
) {
  ctx.fillStyle = glow ? "#000000" : "#18171d";
  ctx.fillRect(0, 0, w, h);

  const sx = w / totalU;
  const sy = h / totalV;
  const gapPx = sx * 0.09;

  for (const k of keys) {
    const kx = k.x * sx + gapPx * 0.5;
    const ky = k.z * sy + gapPx * 0.5;
    const kw = k.w * sx - gapPx;
    const kh = k.h * sy - gapPx;

    if (k.translucent) {
      roundRect(ctx, kx, ky, kw, kh, 8);
      if (glow) {
        const g = ctx.createRadialGradient(kx + kw / 2, ky + kh / 2, kw * 0.05, kx + kw / 2, ky + kh / 2, kw * 0.68);
        g.addColorStop(0, "rgba(56, 232, 255, 0.72)");
        g.addColorStop(0.55, "rgba(20, 192, 236, 0.52)");
        g.addColorStop(1, "rgba(8, 138, 196, 0.28)");
        ctx.fillStyle = g;
        ctx.fill();
        // Faint internal switch stem ring visible through frosted WASD/arrows in photo 06.
        ctx.strokeStyle = "rgba(150, 248, 255, 0.42)";
        ctx.lineWidth = 2;
        ctx.strokeRect(kx + kw * 0.28, ky + kh * 0.26, kw * 0.44, kh * 0.48);
      } else {
        const g = ctx.createRadialGradient(kx + kw / 2, ky + kh / 2, kw * 0.08, kx + kw / 2, ky + kh / 2, kw * 0.72);
        g.addColorStop(0, "#6d737e");
        g.addColorStop(0.7, "#525762");
        g.addColorStop(1, "#3d414a");
        ctx.fillStyle = g;
        ctx.fill();
        ctx.strokeStyle = "rgba(26, 28, 34, 0.45)";
        ctx.lineWidth = 2;
        ctx.strokeRect(kx + kw * 0.3, ky + kh * 0.28, kw * 0.4, kh * 0.44);
      }
    } else if (!glow) {
      roundRect(ctx, kx, ky, kw, kh, 8);
      ctx.fillStyle = "#19181f";
      ctx.fill();
    }

    const fg = glow ? (k.translucent ? "#d8ffff" : "#5ef0ff") : k.translucent ? "#181a20" : "#9da4b0";
    ctx.save();
    if (glow) {
      ctx.shadowColor = "rgba(36, 232, 255, 0.95)";
      ctx.shadowBlur = k.translucent ? 8 : 11;
    }
    ctx.fillStyle = fg;
    ctx.strokeStyle = fg;

    if (k.icon === "os") {
      // Neutral 4-pane window grid (no brand angled perspective).
      const s = Math.min(kw, kh) * 0.26;
      const cx = kx + kw / 2;
      const cy = ky + kh / 2;
      const g2 = 2.2;
      const half = (s - g2) / 2;
      ctx.fillRect(cx - s / 2, cy - s / 2, half, half);
      ctx.fillRect(cx + g2 / 2, cy - s / 2, half, half);
      ctx.fillRect(cx - s / 2, cy + g2 / 2, half, half);
      ctx.fillRect(cx + g2 / 2, cy + g2 / 2, half, half);
    } else if (k.icon === "menu") {
      const s = Math.min(kw, kh) * 0.25;
      const cx = kx + kw / 2;
      const cy = ky + kh / 2;
      ctx.lineWidth = 2;
      ctx.strokeRect(cx - s / 2, cy - s / 2, s, s);
      ctx.fillRect(cx - s * 0.28, cy - s * 0.16, s * 0.56, 2);
      ctx.fillRect(cx - s * 0.28, cy + s * 0.08, s * 0.4, 2);
    } else if (k.power) {
      const cx = kx + kw / 2;
      const cy = ky + kh / 2;
      const r = Math.min(kw, kh) * 0.22;
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      ctx.arc(cx, cy + 1, r, -Math.PI * 0.3, Math.PI * 1.3);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(cx, cy - r - 2);
      ctx.lineTo(cx, cy + 1);
      ctx.stroke();
    } else if (k.label) {
      const isSingle = k.label.length === 1;
      const fontSize = k.h < 0.7 ? 15 : isSingle ? 25 : k.label.length <= 4 ? 16 : 13;
      ctx.font = `${isSingle ? 500 : 600} ${fontSize}px "Inter Variable", "Inter", system-ui, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      const cy = k.sub && k.h >= 0.9 ? ky + kh * 0.58 : ky + kh * 0.52;
      const cx = k.sub && k.h < 0.7 ? kx + kw * 0.66 : kx + kw * 0.5;
      ctx.fillText(k.label, cx, cy);

      if (k.sub) {
        ctx.font = `500 ${k.h < 0.7 ? 12 : 12}px "Inter Variable", "Inter", system-ui, sans-serif`;
        if (k.h < 0.7) {
          ctx.fillText(k.sub, kx + kw * 0.3, ky + kh * 0.52);
        } else if (isSingle && !"789461230.".includes(k.label)) {
          ctx.fillText(k.sub, kx + kw * 0.28, ky + kh * 0.27);
        } else {
          ctx.fillText(k.sub, kx + kw * 0.5, ky + kh * 0.8);
        }
      }
    }

    if (k.homing) {
      ctx.fillRect(kx + kw * 0.38, ky + kh * 0.83, kw * 0.24, 2.2);
    }
    if (k.capsLed) {
      ctx.beginPath();
      ctx.arc(kx + kw * 0.86, ky + kh * 0.5, 2.4, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }
}

/** Cyan under-key perimeter bleed texture on the recessed keyboard well floor (photo 06). */
function drawKeyboardWellGlow(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  keys: KeySpec[],
  totalU: number,
  totalV: number
) {
  ctx.fillStyle = "#000000";
  ctx.fillRect(0, 0, w, h);

  const sx = w / totalU;
  const sy = h / totalV;
  const gapPx = sx * 0.095;

  for (const k of keys) {
    const kx = k.x * sx + gapPx * 0.45;
    const ky = k.z * sy + gapPx * 0.45;
    const kw = k.w * sx - gapPx * 0.9;
    const kh = k.h * sy - gapPx * 0.9;

    ctx.save();
    roundRect(ctx, kx, ky, kw, kh, 7);
    ctx.strokeStyle = k.translucent ? "rgba(95, 248, 255, 0.98)" : "rgba(42, 228, 255, 0.88)";
    ctx.shadowColor = "rgba(28, 222, 255, 0.95)";
    ctx.shadowBlur = k.translucent ? 14 : 9;
    ctx.lineWidth = k.translucent ? 5 : 3.4;
    ctx.stroke();
    ctx.restore();
  }
}

/** Laptop 16:10 screen: deep PlayStation navy glow, flowing light ribbons, white PS_LOGO. */
function drawScreen(ctx: CanvasRenderingContext2D, w: number, h: number) {
  const bg = ctx.createRadialGradient(w * 0.5, h * 0.6, 12, w * 0.5, h * 0.54, w * 0.72);
  bg.addColorStop(0, "#144296");
  bg.addColorStop(0.42, "#071c4a");
  bg.addColorStop(0.82, "#020818");
  bg.addColorStop(1, "#01030a");
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, w, h);

  // Subtle golden-blue PS5 home horizon aura.
  const aura = ctx.createRadialGradient(w * 0.5, h * 0.74, 4, w * 0.5, h * 0.74, w * 0.46);
  aura.addColorStop(0, "rgba(96, 165, 255, 0.24)");
  aura.addColorStop(1, "rgba(10, 30, 80, 0)");
  ctx.fillStyle = aura;
  ctx.fillRect(0, 0, w, h);

  ctx.lineWidth = 2;
  for (let k = 0; k < 10; k++) {
    const alpha = 0.09 + 0.16 * Math.sin((k / 9) * Math.PI);
    ctx.strokeStyle = `rgba(150, 200, 255, ${alpha.toFixed(3)})`;
    ctx.beginPath();
    for (let x = 0; x <= w; x += 8) {
      const v = x / w;
      const yy = h * 0.71 + Math.sin(v * 5.2 + k * 0.17) * h * 0.055 + (k - 4.5) * Math.sin(v * 6.4) * 3.2;
      if (x === 0) ctx.moveTo(x, yy);
      else ctx.lineTo(x, yy);
    }
    ctx.stroke();
  }

  const logoW = w * 0.145;
  const scale = logoW / PS_LOGO_WIDTH;
  ctx.save();
  ctx.translate(w / 2 - logoW / 2, h * 0.43 - (PS_LOGO_HEIGHT * scale) / 2);
  ctx.scale(scale, scale);
  ctx.shadowColor = "rgba(120, 185, 255, 0.88)";
  ctx.shadowBlur = 28;
  ctx.fillStyle = "#ffffff";
  ctx.fill(new Path2D(PS_LOGO));
  ctx.restore();
}

/** Palm-rest stickers (photo 05): blue left & dark+green right rectangles, zero brand logos. */
function createStickersTexture(): THREE.CanvasTexture {
  return makeCanvasTexture(256, 128, (ctx) => {
    ctx.clearRect(0, 0, 256, 128);
    // Left blue sticker.
    roundRect(ctx, 8, 8, 108, 112, 6);
    const blue = ctx.createLinearGradient(8, 8, 116, 120);
    blue.addColorStop(0, "#197ae0");
    blue.addColorStop(1, "#0d57ad");
    ctx.fillStyle = blue;
    ctx.fill();
    ctx.fillStyle = "rgba(255, 255, 255, 0.9)";
    ctx.fillRect(20, 28, 52, 11);
    ctx.fillRect(20, 46, 68, 9);
    ctx.fillStyle = "rgba(255, 255, 255, 0.75)";
    ctx.fillRect(90, 96, 14, 12);

    // Right dark + green header sticker.
    roundRect(ctx, 138, 8, 110, 112, 6);
    ctx.fillStyle = "#121317";
    ctx.fill();
    ctx.save();
    roundRect(ctx, 138, 8, 110, 112, 6);
    ctx.clip();
    ctx.fillStyle = "#76b900";
    ctx.fillRect(138, 8, 110, 34);
    ctx.fillStyle = "rgba(18, 20, 24, 0.78)";
    ctx.fillRect(152, 20, 66, 9);
    ctx.fillStyle = "rgba(255, 255, 255, 0.88)";
    ctx.fillRect(150, 56, 74, 10);
    ctx.fillRect(150, 72, 46, 10);
    ctx.fillStyle = "#76b900";
    ctx.fillRect(138, 114, 110, 6);
    ctx.restore();
  });
}

/**
 * 2.5" HDD top face maps (photo 01):
 * - Albedo: brushed aluminium + stepped white/silver sticker + cobalt-blue right band +
 *   bare-metal spindle circle at x = 62.5%, y = 50% + barcodes & neutral text blocks (no brands).
 * - Roughness/Metalness masks so bare aluminium gleams metallic while the paper label stays satin.
 */
function createDiskTopMaps(): {
  map: THREE.CanvasTexture;
  metalnessMap: THREE.CanvasTexture;
  roughnessMap: THREE.CanvasTexture;
} {
  const w = 1536;
  const h = 1072; // matches 100.2 : 69.85 aspect ratio

  const labelShape = (ctx: CanvasRenderingContext2D) => {
    // Stepped contour of the WD5000LPCX top label (measured from photo 01), with
    // the bare-metal spindle hole subtracted via even-odd fill rule.
    ctx.beginPath();
    ctx.moveTo(w * 0.228, h * 0.088);
    ctx.lineTo(w * 0.905, h * 0.088);
    ctx.quadraticCurveTo(w * 0.962, h * 0.088, w * 0.962, h * 0.19);
    ctx.lineTo(w * 0.962, h * 0.81);
    ctx.quadraticCurveTo(w * 0.962, h * 0.912, w * 0.905, h * 0.912);
    ctx.lineTo(w * 0.228, h * 0.912);
    ctx.lineTo(w * 0.228, h * 0.79);
    // Lower-left fragile tab jutting left.
    ctx.lineTo(w * 0.068, h * 0.79);
    ctx.quadraticCurveTo(w * 0.048, h * 0.79, w * 0.048, h * 0.755);
    ctx.lineTo(w * 0.048, h * 0.625);
    ctx.quadraticCurveTo(w * 0.048, h * 0.595, w * 0.072, h * 0.595);
    ctx.lineTo(w * 0.185, h * 0.595);
    // Arc around left-centre circular breather foil recess.
    ctx.arc(w * 0.118, h * 0.5, h * 0.095, Math.PI * 0.36, -Math.PI * 0.36, true);
    // Upper-left blue badge tab jutting left.
    ctx.lineTo(w * 0.068, h * 0.395);
    ctx.quadraticCurveTo(w * 0.048, h * 0.395, w * 0.048, h * 0.362);
    ctx.lineTo(w * 0.048, h * 0.205);
    ctx.quadraticCurveTo(w * 0.048, h * 0.172, w * 0.068, h * 0.172);
    ctx.lineTo(w * 0.228, h * 0.172);
    ctx.closePath();

    // Subtract bare-metal spindle circle at x = 62.5%, y = 50%, Ø = 40% of width.
    const cx = w * 0.625;
    const cy = h * 0.5;
    const sr = h * 0.202;
    ctx.moveTo(cx + sr, cy);
    ctx.arc(cx, cy, sr, 0, Math.PI * 2, true);
  };

  const map = makeCanvasTexture(w, h, (ctx) => {
    // 1. Brushed aluminium base across the entire stamped cover.
    const baseGrad = ctx.createLinearGradient(0, 0, w, h);
    baseGrad.addColorStop(0, "#d7dce2");
    baseGrad.addColorStop(0.35, "#c5cbd3");
    baseGrad.addColorStop(0.68, "#dde1e7");
    baseGrad.addColorStop(1, "#bfc5ce");
    ctx.fillStyle = baseGrad;
    ctx.fillRect(0, 0, w, h);

    // Fine horizontal aluminium brush lines.
    let s = 4242;
    for (let y = 0; y < h; y += 2) {
      s = (s * 1664525 + 1013904223) >>> 0;
      const a = (((s >>> 24) & 31) - 15) * 0.004;
      ctx.fillStyle = a >= 0 ? `rgba(255,255,255,${a})` : `rgba(0,0,0,${-a})`;
      ctx.fillRect(0, y, w, 2);
    }

    // Stamped recesses at left corners & breather circle (photo 01).
    for (const [rx, ry, rr] of [
      [w * 0.068, h * 0.115, h * 0.068],
      [w * 0.068, h * 0.885, h * 0.068],
      [w * 0.118, h * 0.5, h * 0.072],
    ]) {
      const rg = ctx.createRadialGradient(rx - rr * 0.2, ry - rr * 0.2, rr * 0.1, rx, ry, rr);
      rg.addColorStop(0, "#e4e8ee");
      rg.addColorStop(0.82, "#aeb5bf");
      rg.addColorStop(1, "#8d949e");
      ctx.beginPath();
      ctx.arc(rx, ry, rr, 0, Math.PI * 2);
      ctx.fillStyle = rg;
      ctx.fill();
    }
    // Small black ramp breather notch at mid-left edge.
    ctx.fillStyle = "#181a1f";
    roundRect(ctx, w * 0.004, h * 0.455, w * 0.026, h * 0.09, 8);
    ctx.fill();

    // Bare-metal spindle disc subtle radial sheen before clipping label around it.
    const scx = w * 0.625;
    const scy = h * 0.5;
    const sr = h * 0.202;
    const sg = ctx.createRadialGradient(scx - sr * 0.28, scy - sr * 0.28, sr * 0.05, scx, scy, sr * 1.05);
    sg.addColorStop(0, "#eef1f5");
    sg.addColorStop(0.55, "#c6ccd4");
    sg.addColorStop(0.94, "#9ea5b0");
    sg.addColorStop(1, "#7b818b");
    ctx.beginPath();
    ctx.arc(scx, scy, sr + 4, 0, Math.PI * 2);
    ctx.fillStyle = sg;
    ctx.fill();

    // 2. Printed white/off-white label + cobalt-blue accents clipped to exact label contour.
    ctx.save();
    labelShape(ctx);
    ctx.clip("evenodd");

    ctx.fillStyle = "#e3e5e3";
    ctx.fillRect(0, 0, w, h);

    // Top-left cobalt-blue tab with neutral geometric parallelogram mark (no brand letters).
    ctx.fillStyle = "#1658b8";
    roundRect(ctx, w * 0.045, h * 0.168, w * 0.162, h * 0.23, 18);
    ctx.fill();
    ctx.fillStyle = "#ffffff";
    roundRect(ctx, w * 0.072, h * 0.205, w * 0.088, h * 0.155, 8);
    ctx.fill();
    ctx.fillStyle = "#1658b8";
    for (let i = 0; i < 3; i++) {
      ctx.beginPath();
      const py = h * (0.228 + i * 0.042);
      ctx.moveTo(w * 0.086, py);
      ctx.lineTo(w * 0.144, py - 4);
      ctx.lineTo(w * 0.144, py + 12);
      ctx.lineTo(w * 0.086, py + 16);
      ctx.closePath();
      ctx.fill();
    }
    ctx.fillStyle = "rgba(255,255,255,0.85)";
    ctx.fillRect(w * 0.175, h * 0.22, 6, h * 0.125);

    // Lower-left fragile goblet geometric icon + tiny neutral caution bars.
    ctx.fillStyle = "#1658b8";
    ctx.beginPath();
    ctx.arc(w * 0.086, h * 0.692, 16, Math.PI * 0.5, Math.PI * 1.5, true);
    ctx.fill();
    ctx.fillRect(w * 0.086, h * 0.69, 20, 4);
    ctx.fillRect(w * 0.106, h * 0.674, 4, 36);
    ctx.fillStyle = "#484d56";
    for (let i = 0; i < 3; i++) {
      ctx.fillRect(w * 0.124 + i * 12, h * 0.642, 5, h * 0.105);
    }

    // Vertical text & two long 1D barcodes on the left-middle (matching photo 01's orientation!).
    const drawVerticalBarcode = (bx: number, y0: number, y1: number, bw: number, seed0: number) => {
      let bs = seed0;
      let y = y0;
      ctx.fillStyle = "#1c1e22";
      while (y < y1) {
        bs = (bs * 1664525 + 1013904223) >>> 0;
        const barH = 2.2 + ((bs >>> 28) & 3) * 1.6;
        const gapH = 2.0 + ((bs >>> 24) & 3) * 1.4;
        if (y + barH <= y1) ctx.fillRect(bx, y, bw, barH);
        y += barH + gapH;
      }
    };

    drawVerticalBarcode(w * 0.252, h * 0.14, h * 0.78, 22, 101);
    drawVerticalBarcode(w * 0.342, h * 0.12, h * 0.85, 24, 307);
    drawVerticalBarcode(w * 0.402, h * 0.22, h * 0.85, 22, 919);

    // Vertical technical capacity & neutral part identifiers (rotated -90° like photo 01).
    ctx.save();
    ctx.fillStyle = "#1e2025";
    ctx.translate(w * 0.238, h * 0.78);
    ctx.rotate(-Math.PI / 2);
    ctx.font = '700 44px "Inter Variable", "Inter", system-ui, sans-serif';
    ctx.fillText("500GB", 0, 0);
    ctx.font = '600 22px "Inter Variable", "Inter", system-ui, sans-serif';
    ctx.fillText("HD5000S25", 340, -4);
    ctx.restore();

    for (const [tx, ty, text] of [
      [w * 0.292, h * 0.78, "S/N: NX91AA7426ND"],
      [w * 0.314, h * 0.78, "P/N: 5H20J35762"],
      [w * 0.312, h * 0.28, "5400 RPM"],
      [w * 0.292, h * 0.28, "FW: 02.01A02"],
      [w * 0.382, h * 0.85, "8S5H20J35762W1MP7"],
      [w * 0.442, h * 0.85, "MDL: HD5000S25-7MM"],
    ] as const) {
      ctx.save();
      ctx.translate(tx, ty);
      ctx.rotate(-Math.PI / 2);
      ctx.fillStyle = "#262930";
      ctx.font = '600 20px "Inter Variable", "Inter", system-ui, sans-serif';
      ctx.fillText(text, 0, 0);
      ctx.restore();
    }

    // Upper-middle neutral geometric compliance rings/icons (no trademarked symbols).
    ctx.strokeStyle = "#23262c";
    ctx.lineWidth = 4;
    for (let i = 0; i < 4; i++) {
      const ix = w * (0.49 + i * 0.068);
      const iy = h * 0.195;
      ctx.beginPath();
      ctx.arc(ix, iy, 22, 0, Math.PI * 2);
      ctx.stroke();
      ctx.fillStyle = "#23262c";
      ctx.fillRect(ix - 8, iy - 5, 16, 10);
    }
    ctx.strokeRect(w * 0.48, h * 0.245, 44, 30);

    // Lower-middle fine neutral spec lines & small 2D matrix square near spindle.
    ctx.fillStyle = "#2b2e35";
    for (let r = 0; r < 5; r++) {
      ctx.fillRect(w * 0.48, h * (0.76 + r * 0.024), w * (0.14 - (r % 2) * 0.03), 7);
      ctx.fillRect(w * 0.65, h * (0.76 + r * 0.024), w * (0.09 + (r % 3) * 0.015), 7);
    }
    // Tiny 2D data-matrix grid at lower-right of spindle circle.
    const dmx = w * 0.728;
    const dmy = h * 0.665;
    ctx.fillStyle = "#1d1f24";
    for (let gx = 0; gx < 8; gx++) {
      for (let gy = 0; gy < 8; gy++) {
        if ((gx * 7 + gy * 13 + gx * gy) % 3 !== 0 || gx === 0 || gy === 7) {
          ctx.fillRect(dmx + gx * 5, dmy + gy * 5, 4.2, 4.2);
        }
      }
    }
    // Vertical fine-print lines just left of the blue band.
    ctx.fillStyle = "#3a3e46";
    for (let c = 0; c < 4; c++) {
      ctx.fillRect(w * (0.772 + c * 0.012), h * 0.17, 5, h * 0.68);
    }

    // Cobalt-blue vertical right band (72.6% -> 95.6% in disk coords, here 82.5% -> 96.5% of label).
    const bandX = w * 0.822;
    const bandGrad = ctx.createLinearGradient(bandX, 0, w * 0.965, h);
    bandGrad.addColorStop(0, "#1b63c9");
    bandGrad.addColorStop(1, "#124ca3");
    ctx.fillStyle = bandGrad;
    ctx.fillRect(bandX, 0, w - bandX, h);

    // Neutral white geometric hexagon outline + "500 GB" on the blue vertical band (no brand).
    const hx = bandX + (w * 0.962 - bandX) * 0.48;
    const hy = h * 0.62;
    const hr = 30;
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 4.2;
    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const a = (i * Math.PI) / 3;
      const px = hx + Math.cos(a) * hr;
      const py = hy + Math.sin(a) * hr;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.stroke();

    ctx.save();
    ctx.translate(hx + 2, h * 0.41);
    ctx.rotate(-Math.PI / 2);
    ctx.fillStyle = "#ffffff";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.font = '600 42px "Inter Variable", "Inter", system-ui, sans-serif';
    ctx.fillText("500 GB", 0, 0);
    ctx.restore();

    ctx.restore(); // end label clip

    // Crisp subtle cut-edge outline around label & spindle hole.
    ctx.save();
    labelShape(ctx);
    ctx.strokeStyle = "rgba(0, 0, 0, 0.16)";
    ctx.lineWidth = 2.5;
    ctx.stroke();
    ctx.restore();
  });

  const metalnessMap = makeCanvasTexture(
    512,
    356,
    (ctx) => {
      ctx.scale(512 / w, 356 / h);
      ctx.fillStyle = "#e8e8e8"; // high metalness on exposed aluminium + spindle disc
      ctx.fillRect(0, 0, w, h);
      labelShape(ctx);
      ctx.fillStyle = "#121212"; // non-metallic satin sticker paper
      ctx.fill("evenodd");
    },
    false
  );

  const roughnessMap = makeCanvasTexture(
    512,
    356,
    (ctx) => {
      ctx.scale(512 / w, 356 / h);
      ctx.fillStyle = "#444444"; // ~0.27 roughness on brushed aluminium
      ctx.fillRect(0, 0, w, h);
      labelShape(ctx);
      ctx.fillStyle = "#7a7a7a"; // ~0.48 roughness on printed label
      ctx.fill("evenodd");
    },
    false
  );

  return { map, metalnessMap, roughnessMap };
}

/** Underside green HDD PCB texture with copper trace lines & gold via pads (photo 02). */
function createGreenPcbTexture(): THREE.CanvasTexture {
  return makeCanvasTexture(512, 512, (ctx) => {
    ctx.fillStyle = "#264e27";
    ctx.fillRect(0, 0, 512, 512);
    ctx.strokeStyle = "#356b36";
    ctx.lineWidth = 2;
    for (let i = 0; i < 28; i++) {
      const y = 36 + i * 15;
      ctx.beginPath();
      ctx.moveTo(40 + (i % 5) * 18, y);
      ctx.lineTo(180 + (i % 4) * 25, y);
      ctx.lineTo(230 + (i % 4) * 25, y + 22);
      ctx.lineTo(470, y + 22);
      ctx.stroke();
    }
    // Gold ground/mounting rings (photo 02).
    for (const [gx, gy] of [
      [210, 260],
      [310, 305],
      [220, 48],
      [220, 464],
      [486, 36],
      [486, 476],
    ]) {
      ctx.beginPath();
      ctx.arc(gx, gy, 13, 0, Math.PI * 2);
      ctx.fillStyle = "#cfa44c";
      ctx.fill();
      ctx.beginPath();
      ctx.arc(gx, gy, 6, 0, Math.PI * 2);
      ctx.fillStyle = "#182419";
      ctx.fill();
    }
  });
}

function createGlowTexture(): THREE.CanvasTexture {
  return makeCanvasTexture(128, 128, (ctx) => {
    const g = ctx.createRadialGradient(64, 64, 0, 64, 64, 64);
    g.addColorStop(0, "rgba(255, 255, 255, 1)");
    g.addColorStop(0.22, "rgba(220, 244, 255, 0.65)");
    g.addColorStop(0.55, "rgba(120, 195, 255, 0.2)");
    g.addColorStop(1, "rgba(80, 160, 255, 0)");
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, 128, 128);
  });
}

function createSoftShadowTexture(): THREE.CanvasTexture {
  return makeCanvasTexture(256, 256, (ctx) => {
    const g = ctx.createRadialGradient(128, 128, 8, 128, 128, 126);
    g.addColorStop(0, "rgba(0, 0, 0, 0.78)");
    g.addColorStop(0.42, "rgba(0, 0, 0, 0.52)");
    g.addColorStop(0.75, "rgba(0, 0, 0, 0.16)");
    g.addColorStop(1, "rgba(0, 0, 0, 0)");
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, 256, 256);
  });
}

/**
 * Custom dark-studio softbox environment scene for PMREM:
 * Gives crisp studio softbox reflections on the clear polycarbonate shell, brushed metal,
 * and glossy display bezel while keeping dark studio walls so the matte charcoal laptop
 * never washes out light grey/blue at grazing angles.
 */
function generateStudioEnvironment(pmrem: THREE.PMREMGenerator): THREE.Texture {
  const envScene = new THREE.Scene();
  envScene.background = new THREE.Color(0x06080f);

  const panel = (color: number, intensity: number, w: number, h: number, pos: [number, number, number], look: [number, number, number]) => {
    const mat = new THREE.MeshBasicMaterial({ color: new THREE.Color(color).multiplyScalar(intensity), side: THREE.DoubleSide });
    const mesh = new THREE.Mesh(new THREE.PlaneGeometry(w, h), mat);
    mesh.position.set(...pos);
    mesh.lookAt(...look);
    envScene.add(mesh);
    return { geo: mesh.geometry, mat };
  };

  const parts = [
    // Angled studio softbox strips positioned to catch curved polycarbonate & metal bevels
    // without reflecting flat white across the top window of the tilted clear enclosure.
    panel(0xfffcf8, 4.8, 9.0, 2.4, [-5.5, 7.8, -3.5], [0, 0, 0]),
    panel(0xf4f7ff, 4.4, 2.0, 8.5, [-8.8, 3.6, 3.8], [0, 0, 0]),
    // Low grazing PS5-blue rear rim softbox (kept near horizon so flat decks stay deep charcoal).
    panel(0x4d92ff, 2.7, 9.5, 2.0, [4.8, 0.65, -9.5], [0, 0.35, 0]),
    // Gentle neutral front fill strip.
    panel(0xebeef6, 1.15, 8, 2.0, [4.2, 2.2, 9.0], [0, 0, 0]),
  ];

  const rt = pmrem.fromScene(envScene, 0.03);
  for (const p of parts) {
    p.geo.dispose();
    p.mat.dispose();
  }
  return rt.texture;
}

// ---------------------------------------------------------------------------
// Main scene factory
// ---------------------------------------------------------------------------

export function createDriveScene(
  canvas: HTMLCanvasElement,
  options: { mode: DriveSceneMode; still?: boolean }
): DriveScene {
  const { mode } = options;
  const still = options.still ?? false;

  // Track every GPU resource explicitly so dispose() frees 100% of allocations.
  const geometries: THREE.BufferGeometry[] = [];
  const materials: THREE.Material[] = [];
  const textures: THREE.Texture[] = [];

  const trackGeo = <T extends THREE.BufferGeometry>(g: T): T => {
    geometries.push(g);
    return g;
  };
  const trackMat = <T extends THREE.Material>(m: T): T => {
    materials.push(m);
    return m;
  };
  const trackTex = <T extends THREE.Texture>(t: T): T => {
    textures.push(t);
    return t;
  };

  const renderer = new THREE.WebGLRenderer({
    canvas,
    antialias: true,
    alpha: true,
    powerPreference: "high-performance",
  });
  renderer.setClearColor(0x000000, 0);
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.04;

  const scene = new THREE.Scene();
  const pmrem = new THREE.PMREMGenerator(renderer);
  const environment = trackTex(generateStudioEnvironment(pmrem));
  scene.environment = environment;
  scene.environmentIntensity = 1.0;

  const camera = new THREE.PerspectiveCamera(27.0, 2.5, 0.1, 60);
  const lookAt = new THREE.Vector3(-0.06, 0.96, 0.02);

  // Dark midnight-navy backdrop rendered ONLY into Three.js's internal transmissionRenderTarget
  // (when renderer.getRenderTarget() !== null). Without this, Three.js clears transmissionRenderTarget
  // to (0xffffff, 0.5) whenever canvas clearAlpha < 1, turning empty clear-plastic areas milky white.
  // On the main canvas pass (getRenderTarget() === null), colorWrite is false so the canvas stays 100% transparent.
  const transBgColor = mode === "running" ? 0x060913 : 0x071126;
  const transBackdropMat = trackMat(
    new THREE.MeshBasicMaterial({
      color: transBgColor,
      depthTest: false,
      depthWrite: false,
      toneMapped: false,
    })
  );
  const transBackdrop = new THREE.Mesh(trackGeo(new THREE.PlaneGeometry(40, 24)), transBackdropMat);
  transBackdrop.position.set(0, 1, -8);
  transBackdrop.renderOrder = -1000;
  transBackdrop.frustumCulled = false;
  transBackdrop.onBeforeRender = (r) => {
    transBackdropMat.colorWrite = r.getRenderTarget() !== null;
  };
  scene.add(transBackdrop);

  // Studio product-shot lighting: soft warm-neutral key, grazing PS5 blue rim (kept low in Y
  // so it carves chamfered rear/side edges without tinting horizontal dark charcoal surfaces),
  // subtle neutral fill, and focused drive highlight.
  const hemi = new THREE.HemisphereLight(0xe4e6ee, 0x050508, 0.14);
  scene.add(hemi);

  const keyLight = new THREE.DirectionalLight(0xfffbf6, 2.45);
  keyLight.position.set(-4.0, 7.6, 5.6);
  scene.add(keyLight);

  const rimLight = new THREE.DirectionalLight(0x5496ff, 1.85);
  rimLight.position.set(4.8, 0.32, -8.2);
  scene.add(rimLight);

  const fillLight = new THREE.DirectionalLight(0xedeff5, 0.42);
  fillLight.position.set(4.8, 2.6, 5.8);
  scene.add(fillLight);

  // Focused studio highlight angled toward the clear drive enclosure on the left.
  const driveAccent = new THREE.SpotLight(0xffffff, 4.0, 11, Math.PI * 0.24, 0.65, 1.35);
  driveAccent.position.set(-4.2, 4.2, 3.8);
  driveAccent.target.position.set(-2.66, 0.38, 0.42);
  scene.add(driveAccent);
  scene.add(driveAccent.target);

  const anisotropy = Math.min(8, renderer.capabilities.getMaxAnisotropy());
  const glowMap = trackTex(createGlowTexture());
  const shadowMap = trackTex(createSoftShadowTexture());
  const microGrain = trackTex(createMicroGrainTexture());
  const brushedBump = trackTex(createBrushedMetalBump());

  const rig = new THREE.Group();
  scene.add(rig);

  // Shared helper builders ----------------------------------------------------
  const boxGeoCache = new Map<string, THREE.BoxGeometry>();
  const getBoxGeo = (w: number, h: number, d: number) => {
    const key = `${w.toFixed(5)}_${h.toFixed(5)}_${d.toFixed(5)}`;
    let g = boxGeoCache.get(key);
    if (!g) {
      g = trackGeo(new THREE.BoxGeometry(w, h, d));
      boxGeoCache.set(key, g);
    }
    return g;
  };
  const makeBox = (w: number, h: number, d: number, mat: THREE.Material, x = 0, y = 0, z = 0) => {
    const m = new THREE.Mesh(getBoxGeo(w, h, d), mat);
    m.position.set(x, y, z);
    return m;
  };
  const makePlane = (w: number, d: number, mat: THREE.Material, up = true) => {
    const m = new THREE.Mesh(trackGeo(new THREE.PlaneGeometry(w, d)), mat);
    m.rotation.x = up ? -Math.PI / 2 : Math.PI / 2;
    return m;
  };
  const makeShadowMat = (opacity: number) =>
    trackMat(
      new THREE.MeshBasicMaterial({
        map: shadowMap,
        transparent: true,
        opacity,
        depthWrite: false,
      })
    );
  const makeGlowSprite = (color: number, opacity = 0, depthTest = true) =>
    new THREE.Sprite(
      trackMat(
        new THREE.SpriteMaterial({
          map: glowMap,
          color,
          transparent: true,
          opacity,
          blending: THREE.AdditiveBlending,
          depthWrite: false,
          depthTest,
        })
      )
    );

  // Shared materials ----------------------------------------------------------
  // Dark charcoal with slight cool/purple-plum undertone (matched to photos 05–08),
  // low envMapIntensity & moderate specularIntensity so grazing angles never wash out blue.
  const laptopChassisMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0x222027,
      metalness: 0.06,
      roughness: 0.65,
      bumpMap: microGrain,
      bumpScale: 0.0018,
      specularIntensity: 0.34,
      specularColor: new THREE.Color(0xe2e0e8),
      envMapIntensity: 0.17,
    })
  );
  const laptopWellFloorMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x131217,
      metalness: 0.05,
      roughness: 0.78,
      envMapIntensity: 0.12,
    })
  );
  const touchpadMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0x26242c,
      metalness: 0.05,
      roughness: 0.54,
      clearcoat: 0.05,
      clearcoatRoughness: 0.48,
      specularIntensity: 0.32,
      envMapIntensity: 0.16,
    })
  );
  const touchpadRimMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x3b3944,
      metalness: 0.35,
      roughness: 0.38,
      envMapIntensity: 0.32,
    })
  );
  const hingeMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x16151b,
      metalness: 0.24,
      roughness: 0.5,
      envMapIntensity: 0.24,
    })
  );
  const bezelMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x0b0b0e,
      metalness: 0.06,
      roughness: 0.42,
      bumpMap: microGrain,
      bumpScale: 0.0007,
      envMapIntensity: 0.14,
    })
  );
  const screenGlassUnderlayMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0x05060b,
      metalness: 0.05,
      roughness: 0.12,
      clearcoat: 0.7,
      clearcoatRoughness: 0.1,
      specularIntensity: 0.55,
      envMapIntensity: 0.45,
    })
  );
  const screenTex = trackTex(makeCanvasTexture(1280, 800, (ctx) => drawScreen(ctx, 1280, 800)));
  screenTex.anisotropy = anisotropy;
  const screenMat = trackMat(
    new THREE.MeshBasicMaterial({
      map: screenTex,
      color: 0x000000,
      toneMapped: false,
    })
  );

  const rubberFootMat = trackMat(
    new THREE.MeshStandardMaterial({ color: 0x0e0e12, metalness: 0.04, roughness: 0.85, envMapIntensity: 0.12 })
  );
  const cableJacketMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0x141519,
      metalness: 0.05,
      roughness: 0.45,
      clearcoat: 0.16,
      clearcoatRoughness: 0.52,
      specularIntensity: 0.48,
      envMapIntensity: 0.42,
    })
  );
  const overmoldMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0x16171c,
      metalness: 0.06,
      roughness: 0.5,
      bumpMap: microGrain,
      bumpScale: 0.0012,
      specularIntensity: 0.42,
      envMapIntensity: 0.35,
    })
  );
  const usbShellMetalMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0xd4d9e2,
      metalness: 0.94,
      roughness: 0.22,
      envMapIntensity: 1.35,
    })
  );
  const usb3BlueMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x1368d6,
      metalness: 0.08,
      roughness: 0.38,
      envMapIntensity: 0.4,
    })
  );
  const darkCavityMat = trackMat(
    new THREE.MeshStandardMaterial({ color: 0x050508, metalness: 0.05, roughness: 0.9, envMapIntensity: 0.05 })
  );
  const goldPinMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0xdfb256,
      metalness: 0.96,
      roughness: 0.2,
      envMapIntensity: 1.3,
    })
  );

  // ===========================================================================
  // 1. LAPTOP: ASUS V16 / Vivobook 16 (V3607VU)
  // ===========================================================================

  const laptop = new THREE.Group();
  laptop.position.set(2.34, 0, -0.1);
  laptop.rotation.y = -0.145;
  rig.add(laptop);

  // Soft grounded contact shadow underneath the laptop base.
  const laptopShadow = makePlane(1, 1, makeShadowMat(0.88));
  laptopShadow.scale.set(BASE_W * 1.32, BASE_D * 1.38, 1);
  laptopShadow.position.set(0, 0.002, -0.06);
  laptop.add(laptopShadow);

  // Rubber feet underneath (front pair + long rear thermal-lift strip).
  for (const fx of [-BASE_W * 0.38, BASE_W * 0.38]) {
    const foot = new THREE.Mesh(
      trackGeo(new RoundedBoxGeometry(0.28, FEET_H + 0.006, 0.065, 2, 0.012)),
      rubberFootMat
    );
    foot.position.set(fx, (FEET_H + 0.006) / 2, BASE_D * 0.38);
    laptop.add(foot);
  }
  const rearFoot = new THREE.Mesh(
    trackGeo(new RoundedBoxGeometry(BASE_W * 0.82, FEET_H + 0.01, 0.06, 2, 0.012)),
    rubberFootMat
  );
  rearFoot.position.set(0, (FEET_H + 0.01) / 2, -BASE_D * 0.4);
  laptop.add(rearFoot);

  // Tapered underside belly so the front & side profile has a sleek laptop wedge chamfer.
  const bellyShape = makeRoundedRectShape(BASE_W - 0.075, BASE_D - 0.075, 0.075);
  const bellyGeo = trackGeo(
    new THREE.ExtrudeGeometry(bellyShape, {
      depth: BASE_H * 0.42,
      bevelEnabled: true,
      bevelThickness: 0.022,
      bevelSize: 0.032,
      bevelSegments: 3,
      curveSegments: 10,
    })
  );
  bellyGeo.rotateX(Math.PI / 2);
  const bellyMesh = new THREE.Mesh(bellyGeo, laptopChassisMat);
  bellyMesh.position.y = FEET_H + BASE_H * 0.46;
  laptop.add(bellyMesh);

  // Upper base deck with real extruded holes for the recessed keyboard well & touchpad cavity,
  // and a slightly inset left wall where the side ports sit so port cavities never z-fight.
  const deckCornerR = 0.088;
  const deckShape = makeRoundedRectShape(BASE_W - 0.018, BASE_D - 0.018, deckCornerR);
  // Note: after rotateX(-PI/2), shape +Y maps to world -Z, so cy = -worldZ.
  deckShape.holes.push(makeRoundedRectPath(WELL_W, WELL_D, 0.028, 0, -WELL_Z));
  deckShape.holes.push(makeRoundedRectPath(PAD_W, PAD_D, 0.022, PAD_X, -PAD_Z));

  const upperSlabH = BASE_H * 0.56;
  const deckGeo = trackGeo(
    new THREE.ExtrudeGeometry(deckShape, {
      depth: upperSlabH,
      bevelEnabled: true,
      bevelThickness: 0.009,
      bevelSize: 0.009,
      bevelSegments: 3,
      curveSegments: 12,
    })
  );
  deckGeo.rotateX(-Math.PI / 2);
  const deckMesh = new THREE.Mesh(deckGeo, laptopChassisMat);
  deckMesh.position.y = DECK_Y - upperSlabH - 0.009;
  laptop.add(deckMesh);

  // Solid interior chassis core beneath the recessed keyboard well and touchpad cavity
  // (stopped 3.5 mm shy of the left port bays so left-side port pockets have real depth).
  const coreW = BASE_W - 0.08;
  const coreMesh = makeBox(coreW, BASE_H * 0.72, BASE_D - 0.07, laptopWellFloorMat, 0.02, FEET_H + BASE_H * 0.42, 0);
  laptop.add(coreMesh);

  // Touchpad plate + subtle chamfered edge highlight inside the touchpad recess.
  const padRim = makePlane(PAD_W + 0.004, PAD_D + 0.004, touchpadRimMat);
  padRim.position.set(PAD_X, DECK_Y - 0.0048, PAD_Z);
  laptop.add(padRim);
  const padSurface = makePlane(PAD_W - 0.006, PAD_D - 0.006, touchpadMat);
  padSurface.position.set(PAD_X, DECK_Y - 0.0042, PAD_Z);
  laptop.add(padSurface);

  // Subtle front-lip thumb scoop notch centred in front of the touchpad.
  laptop.add(makeBox(0.58, 0.012, 0.018, hingeMat, PAD_X, DECK_Y - 0.01, BASE_D / 2 - 0.006));

  // Two palm-rest stickers at the front-left (plain blue and dark+green rectangles, no logos).
  const stickersTex = trackTex(createStickersTexture());
  stickersTex.anisotropy = anisotropy;
  const stickersMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      map: stickersTex,
      transparent: true,
      roughness: 0.3,
      metalness: 0.05,
      clearcoat: 0.35,
      envMapIntensity: 0.3,
      polygonOffset: true,
      polygonOffsetFactor: -1,
    })
  );
  const stickersPlane = makePlane(0.41, 0.195, stickersMat);
  stickersPlane.position.set(-BASE_W / 2 + 0.19 + 0.205, DECK_Y + 0.0008, PAD_Z - PAD_D / 2 + 0.1);
  laptop.add(stickersPlane);

  // Keyboard: real instanced 3D beveled chiclet keycaps + cyan underglow bleed + crisp legends.
  const { keys: keySpecs, totalU, totalV } = buildV3607KeyboardSpecs();
  const kbPad = 0.022;
  const kbW = WELL_W - kbPad * 2;
  const kbD = WELL_D - kbPad * 2;
  const unitX = kbW / totalU;
  const unitZ = kbD / totalV;
  const keyH = 1.25 * LAPTOP_MM;
  const wellFloorY = DECK_Y - WELL_DEPTH;

  // Backlit well floor with cyan perimeter halo around every key slot.
  const wellGlowTex = trackTex(
    makeCanvasTexture(1536, 576, (ctx) => drawKeyboardWellGlow(ctx, 1536, 576, keySpecs, totalU, totalV))
  );
  wellGlowTex.anisotropy = anisotropy;
  const wellBacklightMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x111116,
      roughness: 0.82,
      metalness: 0.04,
      emissive: 0xffffff,
      emissiveMap: wellGlowTex,
      emissiveIntensity: 0,
      envMapIntensity: 0.12,
    })
  );
  const wellFloorPlane = makePlane(kbW, kbD, wellBacklightMat);
  wellFloorPlane.position.set(0, wellFloorY + 0.0005, WELL_Z);
  laptop.add(wellFloorPlane);

  // Instanced 3D beveled keycap bodies: standard dark charcoal batch + frosted translucent WASD/arrows batch.
  const keycapGeo = trackGeo(createKeycapGeometry(keyH));
  const standardKeyMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0x18171e,
      metalness: 0.05,
      roughness: 0.58,
      specularIntensity: 0.4,
      envMapIntensity: 0.26,
    })
  );
  const translucentKeyMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0x5c626d,
      metalness: 0.04,
      roughness: 0.36,
      emissive: new THREE.Color(0x1ee6ff),
      emissiveIntensity: 0,
      specularIntensity: 0.55,
      envMapIntensity: 0.35,
    })
  );

  const stdSpecs = keySpecs.filter((k) => !k.translucent);
  const trSpecs = keySpecs.filter((k) => k.translucent);
  const stdInstanced = new THREE.InstancedMesh(keycapGeo, standardKeyMat, stdSpecs.length);
  const trInstanced = new THREE.InstancedMesh(keycapGeo, translucentKeyMat, trSpecs.length);

  const keyGap = unitX * 0.095;
  const dummy = new THREE.Object3D();
  const kbOriginX = -kbW / 2;
  const kbOriginZ = WELL_Z - kbD / 2;

  const placeKeyInstances = (mesh: THREE.InstancedMesh, list: KeySpec[]) => {
    list.forEach((k, idx) => {
      const kw = k.w * unitX - keyGap;
      const kd = k.h * unitZ - keyGap;
      const kx = kbOriginX + (k.x + k.w / 2) * unitX;
      const kz = kbOriginZ + (k.z + k.h / 2) * unitZ;
      dummy.position.set(kx, wellFloorY + 0.0006, kz);
      dummy.scale.set(kw, 1, kd);
      dummy.updateMatrix();
      mesh.setMatrixAt(idx, dummy.matrix);
    });
    mesh.instanceMatrix.needsUpdate = true;
  };
  placeKeyInstances(stdInstanced, stdSpecs);
  placeKeyInstances(trInstanced, trSpecs);
  laptop.add(stdInstanced);
  laptop.add(trInstanced);

  // Merged keycap top-face quads mapped into a crisp 2048×768 legend + cyan emissive atlas.
  const keyTopAlbedo = trackTex(
    makeCanvasTexture(2048, 768, (ctx) => drawKeyboardTopAtlas(ctx, 2048, 768, keySpecs, totalU, totalV, false))
  );
  const keyTopEmissive = trackTex(
    makeCanvasTexture(2048, 768, (ctx) => drawKeyboardTopAtlas(ctx, 2048, 768, keySpecs, totalU, totalV, true))
  );
  keyTopAlbedo.anisotropy = anisotropy;
  keyTopEmissive.anisotropy = anisotropy;

  const keyTopMat = trackMat(
    new THREE.MeshStandardMaterial({
      map: keyTopAlbedo,
      emissive: 0xffffff,
      emissiveMap: keyTopEmissive,
      emissiveIntensity: 0,
      roughness: 0.54,
      metalness: 0.04,
      envMapIntensity: 0.22,
    })
  );

  {
    const topPositions: number[] = [];
    const topNormals: number[] = [];
    const topUvs: number[] = [];
    const topIndices: number[] = [];
    const topY = wellFloorY + 0.0006 + keyH + 0.00035;

    keySpecs.forEach((k, idx) => {
      const kw = (k.w * unitX - keyGap) * 0.895;
      const kd = (k.h * unitZ - keyGap) * 0.895;
      const cx = kbOriginX + (k.x + k.w / 2) * unitX;
      const cz = kbOriginZ + (k.z + k.h / 2) * unitZ;

      const uPadX = (k.w * 0.085) / totalU;
      const uPadZ = (k.h * 0.085) / totalV;
      const u0 = k.x / totalU + uPadX;
      const u1 = (k.x + k.w) / totalU - uPadX;
      const v1 = 1 - (k.z / totalV + uPadZ);
      const v0 = 1 - ((k.z + k.h) / totalV - uPadZ);

      const base = idx * 4;
      topPositions.push(
        cx - kw / 2, topY, cz + kd / 2,
        cx + kw / 2, topY, cz + kd / 2,
        cx + kw / 2, topY, cz - kd / 2,
        cx - kw / 2, topY, cz - kd / 2
      );
      for (let j = 0; j < 4; j++) topNormals.push(0, 1, 0);
      topUvs.push(u0, v0, u1, v0, u1, v1, u0, v1);
      topIndices.push(base, base + 1, base + 2, base, base + 2, base + 3);
    });

    const keyTopsGeo = trackGeo(new THREE.BufferGeometry());
    keyTopsGeo.setAttribute("position", new THREE.Float32BufferAttribute(topPositions, 3));
    keyTopsGeo.setAttribute("normal", new THREE.Float32BufferAttribute(topNormals, 3));
    keyTopsGeo.setAttribute("uv", new THREE.Float32BufferAttribute(topUvs, 2));
    keyTopsGeo.setIndex(topIndices);
    laptop.add(new THREE.Mesh(keyTopsGeo, keyTopMat));
  }

  // Left-side ports (V3607VU order: DC-in, HDMI 2.1, USB-C, USB-A with blue tongue, 3.5mm audio).
  // Build recessed port housings framed flush at x = -BASE_W / 2 so the USB-A plug physically enters the port.
  const sideX = -BASE_W / 2 + 0.002;
  const addPortFrame = (z: number, h: number, w: number, depth: number, rimMat: THREE.Material) => {
    const t = 0.0055;
    const grp = new THREE.Group();
    grp.position.set(sideX, PORT_Y, z);
    // Dark interior pocket back & walls (set inside -BASE_W/2 -> +X).
    grp.add(makeBox(0.006, h, w, darkCavityMat, depth, 0, 0));
    grp.add(makeBox(depth, t, w + t * 2, rimMat, depth / 2, h / 2 + t / 2, 0));
    grp.add(makeBox(depth, t, w + t * 2, rimMat, depth / 2, -h / 2 - t / 2, 0));
    grp.add(makeBox(depth, h, t, rimMat, depth / 2, 0, w / 2 + t / 2));
    grp.add(makeBox(depth, h, t, rimMat, depth / 2, 0, -w / 2 - t / 2));
    laptop.add(grp);
    return grp;
  };

  // 1. DC-in rectangular power connector.
  const dcPort = addPortFrame(PORT_DC_Z, 0.042, 0.11, 0.09, hingeMat);
  dcPort.add(makeBox(0.06, 0.012, 0.04, goldPinMat, 0.048, 0, 0));

  // 2. HDMI 2.1 port.
  const hdmiPort = addPortFrame(PORT_HDMI_Z, 0.046, 0.142, 0.09, usbShellMetalMat);
  hdmiPort.add(makeBox(0.065, 0.01, 0.098, hingeMat, 0.045, 0.003, 0));

  // 3. USB 3.2 Type-C oval port.
  const usbcPort = addPortFrame(PORT_USBC_Z, 0.028, 0.086, 0.08, usbShellMetalMat);
  usbcPort.add(makeBox(0.055, 0.007, 0.058, hingeMat, 0.04, 0, 0));

  // 4. USB 3.2 Type-A port (12.0 × 4.5 mm internal mouth + blue USB 3.0 tongue along top half).
  const usbaMouthW = 12.6 * LAPTOP_MM;
  const usbaMouthH = 5.0 * LAPTOP_MM;
  const usbaPort = addPortFrame(PORT_USBA_Z, usbaMouthH, usbaMouthW, USBA_TONGUE_LEN + 0.03, usbShellMetalMat);
  usbaPort.add(makeBox(0.095, 0.013, 0.098, usb3BlueMat, 0.062, usbaMouthH * 0.22, 0));

  // 5. 3.5 mm audio combo jack.
  const audioRing = new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(0.022, 0.022, 0.012, 18)), hingeMat);
  audioRing.rotation.z = Math.PI / 2;
  audioRing.position.set(sideX + 0.005, PORT_Y, PORT_AUDIO_Z);
  laptop.add(audioRing);
  const audioBore = new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(0.015, 0.015, 0.016, 16)), darkCavityMat);
  audioBore.rotation.z = Math.PI / 2;
  audioBore.position.set(sideX + 0.004, PORT_Y, PORT_AUDIO_Z);
  laptop.add(audioBore);

  // Two rear hinge barrels sitting coaxially on the lid pivot axis (photos 05, 06, 08).
  const hingeBarrelGeo = trackGeo(new THREE.CylinderGeometry(0.036, 0.036, 0.165, 20));
  hingeBarrelGeo.rotateZ(Math.PI / 2);
  for (const hx of [-1.36, 1.36]) {
    const barrel = new THREE.Mesh(hingeBarrelGeo, hingeMat);
    barrel.position.set(hx, HINGE_Y, HINGE_Z);
    laptop.add(barrel);
  }

  // Lid group pivoting around the exact hinge axis (0° closed flat -> 112° open).
  const lidPivot = new THREE.Group();
  lidPivot.position.set(0, HINGE_Y, HINGE_Z);
  laptop.add(lidPivot);

  // Outer matte dark-charcoal lid shell (plain outer face, no brand logo).
  const lidShape = makeRoundedRectShape(LID_W - 0.018, LID_D - 0.018, 0.088);
  const lidGeo = trackGeo(
    new THREE.ExtrudeGeometry(lidShape, {
      depth: LID_T * 0.68,
      bevelEnabled: true,
      bevelThickness: 0.0055,
      bevelSize: 0.0085,
      bevelSegments: 3,
      curveSegments: 12,
    })
  );
  lidGeo.rotateX(-Math.PI / 2);
  const lidShell = new THREE.Mesh(lidGeo, laptopChassisMat);
  // In lidPivot coords, -Y faces the user when opened (-112°), while +Y is the outer back shell.
  // Placing lidShell at y = +0.011 keeps its bottom bevel (+0.0055) cleanly behind the screen planes.
  lidShell.position.set(0, 0.011, LID_D / 2);
  lidPivot.add(lidShell);

  // Inner raised matte-black bezel frame (6.2 mm side bezels, 9.5 mm top bezel, 19.5 mm bottom chin).
  const topBezel = 9.5 * LAPTOP_MM;
  const botChin = 19.5 * LAPTOP_MM;
  const screenCenterZ = botChin + SCREEN_H / 2 + (LID_D - botChin - topBezel - SCREEN_H) * 0.5;
  const bezelFrameShape = makeRoundedRectShape(LID_W - 0.02, LID_D - 0.02, 0.082);
  bezelFrameShape.holes.push(makeRoundedRectPath(SCREEN_W, SCREEN_H, 0.014, 0, -(screenCenterZ - LID_D / 2)));
  const bezelFrameGeo = trackGeo(
    new THREE.ExtrudeGeometry(bezelFrameShape, {
      depth: 0.007,
      bevelEnabled: true,
      bevelThickness: 0.0018,
      bevelSize: 0.002,
      bevelSegments: 2,
      curveSegments: 10,
    })
  );
  bezelFrameGeo.rotateX(-Math.PI / 2);
  const bezelFrame = new THREE.Mesh(bezelFrameGeo, bezelMat);
  bezelFrame.position.set(0, -0.003, LID_D / 2);
  lidPivot.add(bezelFrame);

  // Glossy black LCD panel underlay (y = +0.0015) + emissive toneMap-exempt screen plane (y = -0.0005).
  const screenGlass = makePlane(SCREEN_W + 0.008, SCREEN_H + 0.008, screenGlassUnderlayMat, false);
  screenGlass.position.set(0, 0.0015, screenCenterZ);
  lidPivot.add(screenGlass);

  const screenMesh = makePlane(SCREEN_W, SCREEN_H, screenMat, false);
  screenMesh.position.set(0, -0.0005, screenCenterZ);
  lidPivot.add(screenMesh);

  // Webcam lens dot + dual mic pinholes in the top bezel (photo 08).
  const camZ = LID_D - topBezel * 0.52;
  const camHousing = new THREE.Mesh(
    trackGeo(new THREE.CylinderGeometry(0.015, 0.015, 0.0025, 16)),
    darkCavityMat
  );
  camHousing.position.set(0, -0.0052, camZ);
  lidPivot.add(camHousing);
  const camLens = new THREE.Mesh(
    trackGeo(new THREE.CylinderGeometry(0.008, 0.008, 0.003, 14)),
    trackMat(new THREE.MeshPhysicalMaterial({ color: 0x0b1630, roughness: 0.05, metalness: 0.2, clearcoat: 1 }))
  );
  camLens.position.set(0, -0.0056, camZ);
  lidPivot.add(camLens);
  for (const mx of [-0.09, 0.09]) {
    const mic = new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(0.0038, 0.0038, 0.0025, 10)), darkCavityMat);
    mic.position.set(mx, -0.0052, camZ);
    lidPivot.add(mic);
  }

  const portGlow = makeGlowSprite(0x6bd4ff);
  portGlow.position.set(-BASE_W / 2 - 0.035, PORT_Y, PORT_USBA_Z);
  laptop.add(portGlow);

  const flash = makeGlowSprite(0xc8ecff);
  flash.position.copy(portGlow.position);
  laptop.add(flash);

  // ===========================================================================
  // 2. CLEAR USB 3.0 ENCLOSURE + 2.5" SATA HDD (WD5000LPCX)
  // ===========================================================================

  const drive = new THREE.Group();
  drive.position.set(-2.66, 0.38, 0.42);
  drive.rotation.order = "YXZ";
  drive.rotation.set(0.36, -0.07, -0.03);
  rig.add(drive);

  const driveShadow = makePlane(1, 1, makeShadowMat(0.68));
  driveShadow.scale.set(CASE_L * 1.52, CASE_W * 1.82, 1);
  driveShadow.position.set(drive.position.x, 0.003, drive.position.z + 0.08);
  rig.add(driveShadow);

  // --- 2A. Black USB-to-SATA bridge PCB at the +X short end (photos 01, 02, 03) ---
  const bridgeGroup = new THREE.Group();
  drive.add(bridgeGroup);

  const blackPcbMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x131519,
      metalness: 0.14,
      roughness: 0.56,
      envMapIntensity: 0.45,
    })
  );
  const icChipMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x1d1f25,
      metalness: 0.12,
      roughness: 0.42,
      envMapIntensity: 0.4,
    })
  );
  const smdCapMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0xdce1e9,
      metalness: 0.92,
      roughness: 0.2,
      envMapIntensity: 1.35,
    })
  );

  const pcbT = 1.4 * DRIVE_MM;
  const pcbY = -1.6 * DRIVE_MM;
  bridgeGroup.add(makeBox(BRIDGE_L, pcbT, BRIDGE_W, blackPcbMat, BRIDGE_X, pcbY, 0));

  // Black 22-pin SATA receptacle (38.5 mm wide) along the inner -X edge of the bridge PCB.
  const sataSpanW = 38.5 * DRIVE_MM;
  const sataPlasticMat = trackMat(
    new THREE.MeshStandardMaterial({ color: 0x16171b, metalness: 0.08, roughness: 0.52, envMapIntensity: 0.35 })
  );
  bridgeGroup.add(makeBox(5.2 * DRIVE_MM, 5.4 * DRIVE_MM, sataSpanW, sataPlasticMat, SATA_SOCKET_X, pcbY + 2.4 * DRIVE_MM, 0));

  // Row of surface-mount gull-wing pins soldered from the SATA socket onto the black PCB (photo 01).
  const sataPinsInst = new THREE.InstancedMesh(
    trackGeo(new THREE.BoxGeometry(2.6 * DRIVE_MM, 0.7 * DRIVE_MM, 0.7 * DRIVE_MM)),
    usbShellMetalMat,
    22
  );
  for (let i = 0; i < 22; i++) {
    const pz = -sataSpanW * 0.44 + (i / 21) * sataSpanW * 0.88 + (i >= 7 ? 1.8 * DRIVE_MM : -0.8 * DRIVE_MM);
    dummy.position.set(SATA_SOCKET_X + 3.4 * DRIVE_MM, pcbY + pcbT / 2 + 0.35 * DRIVE_MM, pz);
    dummy.rotation.set(0, 0, 0);
    dummy.scale.set(1, 1, 1);
    dummy.updateMatrix();
    sataPinsInst.setMatrixAt(i, dummy.matrix);
  }
  sataPinsInst.instanceMatrix.needsUpdate = true;
  bridgeGroup.add(sataPinsInst);

  // Iconic 45°-rotated square QFN bridge controller IC in upper-half of bridge PCB (photo 01).
  const qfn = makeBox(6.2 * DRIVE_MM, 1.1 * DRIVE_MM, 6.2 * DRIVE_MM, icChipMat, BRIDGE_X + 1.8 * DRIVE_MM, pcbY + pcbT / 2 + 0.55 * DRIVE_MM, -11.5 * DRIVE_MM);
  qfn.rotation.y = Math.PI / 4;
  bridgeGroup.add(qfn);
  const qfnPads = makeBox(7.2 * DRIVE_MM, 0.35 * DRIVE_MM, 7.2 * DRIVE_MM, usbShellMetalMat, qfn.position.x, pcbY + pcbT / 2 + 0.18 * DRIVE_MM, qfn.position.z);
  qfnPads.rotation.y = Math.PI / 4;
  bridgeGroup.add(qfnPads);

  // Two cylindrical silver SMD electrolytic capacitors in lower half of bridge PCB (photo 01).
  const capGeo = trackGeo(new THREE.CylinderGeometry(2.2 * DRIVE_MM, 2.2 * DRIVE_MM, 3.6 * DRIVE_MM, 18));
  for (const cz of [8.2 * DRIVE_MM, 13.8 * DRIVE_MM]) {
    const cap = new THREE.Mesh(capGeo, smdCapMat);
    cap.position.set(BRIDGE_X + 1.2 * DRIVE_MM, pcbY + pcbT / 2 + 1.8 * DRIVE_MM, cz);
    bridgeGroup.add(cap);
  }

  // White/beige crystal/connector block + SOIC-8 flash IC + tiny SMD passives (photo 01).
  const beigeMat = trackMat(new THREE.MeshStandardMaterial({ color: 0xd8d3c5, metalness: 0.15, roughness: 0.45 }));
  bridgeGroup.add(makeBox(2.6 * DRIVE_MM, 1.5 * DRIVE_MM, 3.4 * DRIVE_MM, beigeMat, BRIDGE_X + 4.8 * DRIVE_MM, pcbY + pcbT / 2 + 0.75 * DRIVE_MM, -28.5 * DRIVE_MM));
  bridgeGroup.add(makeBox(3.8 * DRIVE_MM, 1.2 * DRIVE_MM, 4.8 * DRIVE_MM, icChipMat, BRIDGE_X + 0.5 * DRIVE_MM, pcbY + pcbT / 2 + 0.6 * DRIVE_MM, 24.5 * DRIVE_MM));
  for (const [rx, rz] of [
    [-2.5, -24],
    [-2.5, -19],
    [4.2, -19],
    [4.5, 19],
    [-2.2, 22],
  ] as const) {
    bridgeGroup.add(
      makeBox(1.8 * DRIVE_MM, 0.8 * DRIVE_MM, 1.1 * DRIVE_MM, beigeMat, BRIDGE_X + rx * DRIVE_MM, pcbY + pcbT / 2 + 0.4 * DRIVE_MM, rz * DRIVE_MM)
    );
  }

  // USB 3.0 Micro-B female receptacle mounted at the centre of the +X edge (photos 01 & 03).
  const microPortW = 12.6 * DRIVE_MM;
  const microPortH = 3.0 * DRIVE_MM;
  const microReceptacleShape = makeMicroBShape(microPortW, microPortH);
  const microReceptacleGeo = trackGeo(
    new THREE.ExtrudeGeometry(microReceptacleShape, { depth: 6.2 * DRIVE_MM, bevelEnabled: false, curveSegments: 6 })
  );
  microReceptacleGeo.rotateY(Math.PI / 2);
  const microReceptacle = new THREE.Mesh(microReceptacleGeo, usbShellMetalMat);
  microReceptacle.position.set(CASE_L / 2 - WALL_T - 5.6 * DRIVE_MM, MICRO_PORT_Y, 0);
  bridgeGroup.add(microReceptacle);
  bridgeGroup.add(makeBox(1.2 * DRIVE_MM, microPortH * 0.72, microPortW * 0.88, darkCavityMat, CASE_L / 2 - 0.3 * DRIVE_MM, MICRO_PORT_Y, 0));

  // Blue status SMD LED + clear light-pipe tube right beside the Micro-B port (photos 01 & 03).
  const ledZ = -10.5 * DRIVE_MM;
  const ledMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x0e2245,
      emissive: 0x2f8eff,
      emissiveIntensity: 0,
      roughness: 0.3,
    })
  );
  const ledMesh = makeBox(1.8 * DRIVE_MM, 1.4 * DRIVE_MM, 2.2 * DRIVE_MM, ledMat, CASE_L / 2 - WALL_T - 3.2 * DRIVE_MM, pcbY + pcbT / 2 + 0.7 * DRIVE_MM, ledZ);
  bridgeGroup.add(ledMesh);

  // Local point light inside the bridge bay so the blue status LED illuminates the PCB & clear walls.
  const ledPointLight = new THREE.PointLight(0x3a94ff, 0, 1.6, 2.0);
  ledPointLight.position.set(ledMesh.position.x - 0.02, ledMesh.position.y + 0.04, ledZ);
  drive.add(ledPointLight);

  const ledGlow = makeGlowSprite(0x4ea2ff, 0, false);
  ledGlow.position.set(ledMesh.position.x + 0.01, ledMesh.position.y + 0.01, ledZ);
  ledGlow.scale.setScalar(0.38);
  drive.add(ledGlow);

  // --- 2B. 2.5" SATA HDD (WD5000LPCX, 7 mm slim) ---
  const disk = new THREE.Group();
  drive.add(disk);

  const hdaCastMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0x1f2127,
      metalness: 0.48,
      roughness: 0.52,
      envMapIntensity: 0.65,
    })
  );
  const brushedAlumMat = trackMat(
    new THREE.MeshStandardMaterial({
      color: 0xd5dae2,
      metalness: 0.88,
      roughness: 0.25,
      bumpMap: brushedBump,
      bumpScale: 0.0012,
      envMapIntensity: 1.35,
    })
  );

  // Dark cast-aluminium HDA frame + silver milled side band.
  const hdaBody = new THREE.Mesh(
    trackGeo(new RoundedBoxGeometry(DISK_L - 2.0 * DRIVE_MM, DISK_H * 0.84, DISK_W, 3, 1.4 * DRIVE_MM)),
    hdaCastMat
  );
  hdaBody.position.x = -1.0 * DRIVE_MM;
  disk.add(hdaBody);

  // Stamped brushed-aluminium top cover (top surface sits right at y = DISK_H / 2).
  const topCoverShape = makeRoundedRectShape(DISK_L - 3.2 * DRIVE_MM, DISK_W - 2.2 * DRIVE_MM, 3.2 * DRIVE_MM);
  const topCoverGeo = trackGeo(
    new THREE.ExtrudeGeometry(topCoverShape, {
      depth: DISK_H * 0.14,
      bevelEnabled: true,
      bevelThickness: DISK_H * 0.05,
      bevelSize: 0.8 * DRIVE_MM,
      bevelSegments: 2,
      curveSegments: 8,
    })
  );
  topCoverGeo.rotateX(-Math.PI / 2);
  const topCover = new THREE.Mesh(topCoverGeo, brushedAlumMat);
  topCover.position.set(-1.4 * DRIVE_MM, DISK_H * 0.31, 0);
  disk.add(topCover);

  // Printed top label + exposed brushed aluminium spindle & border (with per-texel metalness/roughness).
  const diskTopMaps = createDiskTopMaps();
  trackTex(diskTopMaps.map).anisotropy = anisotropy;
  trackTex(diskTopMaps.metalnessMap);
  trackTex(diskTopMaps.roughnessMap);

  const diskTopMat = trackMat(
    new THREE.MeshStandardMaterial({
      map: diskTopMaps.map,
      metalnessMap: diskTopMaps.metalnessMap,
      roughnessMap: diskTopMaps.roughnessMap,
      metalness: 1.0,
      roughness: 1.0,
      bumpMap: brushedBump,
      bumpScale: 0.0005,
      envMapIntensity: 1.2,
      polygonOffset: true,
      polygonOffsetFactor: -1,
    })
  );
  const diskTopFace = makePlane(DISK_L - 4.8 * DRIVE_MM, DISK_W - 3.8 * DRIVE_MM, diskTopMat);
  diskTopFace.position.set(-1.4 * DRIVE_MM, DISK_H * 0.5 + 0.0014, 0);
  disk.add(diskTopFace);

  // 6 tiny silver Torx cover screws at the 4 corners & 2 mid-edges (photo 01).
  const screwGeo = trackGeo(new THREE.CylinderGeometry(1.65 * DRIVE_MM, 1.65 * DRIVE_MM, 0.7 * DRIVE_MM, 14));
  const screwCoords: [number, number][] = [
    [-DISK_L * 0.455, -DISK_W * 0.445],
    [-DISK_L * 0.455, DISK_W * 0.445],
    [-DISK_L * 0.02, -DISK_W * 0.455],
    [-DISK_L * 0.02, DISK_W * 0.455],
    [DISK_L * 0.435, -DISK_W * 0.445],
    [DISK_L * 0.435, DISK_W * 0.445],
  ];
  const screwsInst = new THREE.InstancedMesh(screwGeo, usbShellMetalMat, screwCoords.length);
  screwCoords.forEach(([sx, sz], idx) => {
    dummy.position.set(sx, DISK_H * 0.5 + 0.002, sz);
    dummy.rotation.set(0, 0, 0);
    dummy.scale.set(1, 1, 1);
    dummy.updateMatrix();
    screwsInst.setMatrixAt(idx, dummy.matrix);
  });
  screwsInst.instanceMatrix.needsUpdate = true;
  disk.add(screwsInst);

  // Underside green PCB + shiny stamped foil shield (photo 02).
  const greenPcbTex = trackTex(createGreenPcbTexture());
  greenPcbTex.anisotropy = anisotropy;
  const greenPcbMat = trackMat(
    new THREE.MeshStandardMaterial({
      map: greenPcbTex,
      metalness: 0.18,
      roughness: 0.52,
      envMapIntensity: 0.55,
    })
  );
  const greenPcb = makePlane(DISK_L * 0.72, DISK_W * 0.92, greenPcbMat, false);
  greenPcb.position.set(DISK_L * 0.11, -DISK_H / 2 - 0.001, 0);
  disk.add(greenPcb);

  const pcbShield = makePlane(DISK_L * 0.21, DISK_W * 0.42, brushedAlumMat, false);
  pcbShield.position.set(DISK_L * 0.3, -DISK_H / 2 - 0.0022, DISK_W * 0.18);
  disk.add(pcbShield);

  // Connector end (+X of disk): SATA 7-pin data + 15-pin power male tongue & gold fingers.
  disk.add(makeBox(4.0 * DRIVE_MM, 3.2 * DRIVE_MM, 36.5 * DRIVE_MM, sataPlasticMat, DISK_L / 2 - 1.5 * DRIVE_MM, -0.4 * DRIVE_MM, 0));
  const goldFingers = makePlane(2.6 * DRIVE_MM, 32.0 * DRIVE_MM, goldPinMat);
  goldFingers.position.set(DISK_L / 2 - 1.2 * DRIVE_MM, 1.25 * DRIVE_MM, 0);
  disk.add(goldFingers);

  // --- 2C. Clear polycarbonate enclosure ("capsule", photos 01, 02, 03) ---
  // Outer glass-clear injection-molded shell using MeshPhysicalMaterial transmission + IOR 1.5,
  // paired with internal transmissive guide rails, partition stopper ribs, corner screw bosses,
  // and light-pipe post so edges show authentic double-wall polycarbonate refraction!
  const clearShellMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0xffffff,
      metalness: 0,
      roughness: 0.006,
      transmission: 1.0,
      thickness: 0.15,
      ior: 1.5,
      clearcoat: 1.0,
      clearcoatRoughness: 0.032,
      specularIntensity: 0.92,
      specularColor: new THREE.Color(0xffffff),
      attenuationColor: new THREE.Color(0xdceaff),
      attenuationDistance: 2.4,
      envMapIntensity: 1.3,
    })
  );

  // Internal clear polycarbonate ribs/rails rendered just before the outer shell with depthWrite=false
  // so both the internal wall edges AND the outer curved shell catch specular rim highlights cleanly.
  const clearInnerRibMat = trackMat(
    new THREE.MeshPhysicalMaterial({
      color: 0xf4f8ff,
      metalness: 0,
      roughness: 0.015,
      transmission: 1.0,
      thickness: 0.05,
      ior: 1.5,
      clearcoat: 0.85,
      clearcoatRoughness: 0.04,
      specularIntensity: 0.82,
      envMapIntensity: 1.15,
      depthWrite: false,
    })
  );

  const innerRibs = new THREE.Group();
  drive.add(innerRibs);

  const addInnerRib = (mesh: THREE.Mesh) => {
    mesh.renderOrder = 1;
    innerRibs.add(mesh);
  };

  // Perimeter internal wall guide rails (creates the bright double-edge refraction line in photo 01).
  const railH = CASE_H - WALL_T * 2.1;
  addInnerRib(makeBox(CASE_L - WALL_T * 2.6, railH, 1.3 * DRIVE_MM, clearInnerRibMat, 0, 0, -CASE_W / 2 + WALL_T * 1.45));
  addInnerRib(makeBox(CASE_L - WALL_T * 2.6, railH, 1.3 * DRIVE_MM, clearInnerRibMat, 0, 0, CASE_W / 2 - WALL_T * 1.45));
  addInnerRib(makeBox(1.3 * DRIVE_MM, railH, CASE_W - WALL_T * 3.2, clearInnerRibMat, -CASE_L / 2 + WALL_T * 1.45, 0, 0));

  // Two vertical internal partition stopper tabs between disk bay and bridge PCB bay (photos 01 & 02).
  const partX = SATA_SOCKET_X - 2.2 * DRIVE_MM;
  for (const sgn of [-1, 1]) {
    addInnerRib(
      makeBox(2.4 * DRIVE_MM, railH * 0.92, 14.5 * DRIVE_MM, clearInnerRibMat, partX, 0, sgn * (CASE_W / 2 - WALL_T - 7.5 * DRIVE_MM))
    );
  }

  // Four clear cylindrical corner bosses (including the two bridge-PCB screw posts in photo 02)
  // plus the two cylindrical light-pipe tubes beside the Micro-B port in photo 03.
  const bossGeo = trackGeo(new THREE.CylinderGeometry(2.6 * DRIVE_MM, 2.6 * DRIVE_MM, railH * 0.9, 16));
  for (const [bx, bz] of [
    [BRIDGE_X + 3.0 * DRIVE_MM, -CASE_W / 2 + 6.0 * DRIVE_MM],
    [BRIDGE_X + 3.0 * DRIVE_MM, CASE_W / 2 - 6.0 * DRIVE_MM],
    [-CASE_L / 2 + 6.2 * DRIVE_MM, -CASE_W / 2 + 6.2 * DRIVE_MM],
    [-CASE_L / 2 + 6.2 * DRIVE_MM, CASE_W / 2 - 6.2 * DRIVE_MM],
  ]) {
    const boss = new THREE.Mesh(bossGeo, clearInnerRibMat);
    boss.position.set(bx, 0, bz);
    addInnerRib(boss);
  }

  const lightPipeGeo = trackGeo(new THREE.CylinderGeometry(1.5 * DRIVE_MM, 1.5 * DRIVE_MM, 5.2 * DRIVE_MM, 14));
  lightPipeGeo.rotateZ(Math.PI / 2);
  for (const lz of [ledZ, ledZ + 4.2 * DRIVE_MM]) {
    const pipe = new THREE.Mesh(lightPipeGeo, clearInnerRibMat);
    pipe.position.set(CASE_L / 2 - WALL_T - 2.4 * DRIVE_MM, MICRO_PORT_Y + 0.8 * DRIVE_MM, lz);
    addInnerRib(pipe);
  }

  // Outer clear polycarbonate capsule with generous pill-rounded edge profile (photo 03)
  // and subtle mid-perimeter mold parting seam line.
  const capsuleGeo = trackGeo(new RoundedBoxGeometry(CASE_L, CASE_H, CASE_W, 6, CASE_H * 0.36));
  const capsuleMesh = new THREE.Mesh(capsuleGeo, clearShellMat);
  capsuleMesh.renderOrder = 2;
  drive.add(capsuleMesh);

  // Subtle injection-mold parting seam running around the mid-plane of the two-piece clear shell (photo 03).
  const seamShape = makeRoundedRectShape(CASE_L + 0.003, CASE_W + 0.003, CASE_H * 0.36);
  seamShape.holes.push(makeRoundedRectPath(CASE_L - 0.008, CASE_W - 0.008, CASE_H * 0.33));
  const seamGeo = trackGeo(new THREE.ExtrudeGeometry(seamShape, { depth: 0.0035, bevelEnabled: false, curveSegments: 10 }));
  seamGeo.rotateX(Math.PI / 2);
  const seamMat = trackMat(
    new THREE.MeshBasicMaterial({
      color: 0xd8e8ff,
      transparent: true,
      opacity: 0.22,
      depthWrite: false,
    })
  );
  const seamMesh = new THREE.Mesh(seamGeo, seamMat);
  seamMesh.position.y = 0.0018;
  seamMesh.renderOrder = 3;
  drive.add(seamMesh);

  // ===========================================================================
  // 3. CABLE & PLUGS: USB 3.0 Micro-B (case end) -> Matte Black Tube -> USB-A (laptop end)
  // ===========================================================================

  // --- 3A. USB 3.0 Micro-B plug, always seated in the case's +X port (photo 04) ---
  const microPlug = new THREE.Group();
  microPlug.position.set(CASE_L / 2 + 0.4 * DRIVE_MM, MICRO_PORT_Y, 0);
  drive.add(microPlug);

  // Exposed narrow rim of the split two-lobe Micro-B metal shield right at the port interface.
  const microTongueShape = makeMicroBShape(12.25 * DRIVE_MM, 2.55 * DRIVE_MM);
  const microTongueGeo = trackGeo(
    new THREE.ExtrudeGeometry(microTongueShape, { depth: 3.4 * DRIVE_MM, bevelEnabled: false, curveSegments: 6 })
  );
  microTongueGeo.rotateY(Math.PI / 2);
  const microTongueMesh = new THREE.Mesh(microTongueGeo, usbShellMetalMat);
  microTongueMesh.position.x = -1.2 * DRIVE_MM;
  microPlug.add(microTongueMesh);

  // Chamfered octagonal black overmold housing (photo 04).
  const microBodyLen = 19.5 * DRIVE_MM;
  const microBodyShape = makeMicroBOvermoldShape(16.2 * DRIVE_MM, 7.6 * DRIVE_MM);
  const microBodyGeo = trackGeo(
    new THREE.ExtrudeGeometry(microBodyShape, {
      depth: microBodyLen,
      bevelEnabled: true,
      bevelThickness: 0.9 * DRIVE_MM,
      bevelSize: 0.8 * DRIVE_MM,
      bevelSegments: 2,
    })
  );
  microBodyGeo.rotateY(Math.PI / 2);
  const microBodyMesh = new THREE.Mesh(microBodyGeo, overmoldMat);
  microBodyMesh.position.x = 2.0 * DRIVE_MM;
  microPlug.add(microBodyMesh);

  // Segmented tapered strain-relief collar exiting +X.
  const microBootStart = 2.0 * DRIVE_MM + microBodyLen;
  for (let i = 0; i < 3; i++) {
    const r0 = (3.4 - i * 0.32) * DRIVE_MM;
    const r1 = (3.1 - i * 0.32) * DRIVE_MM;
    const seg = new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(r1, r0, 3.0 * DRIVE_MM, 16)), cableJacketMat);
    seg.rotation.z = -Math.PI / 2;
    seg.position.x = microBootStart + (i + 0.5) * 3.2 * DRIVE_MM;
    microPlug.add(seg);
  }

  // --- 3B. USB-A plug at the laptop end (+X points into the laptop's left-side USB-A port) ---
  const plug = new THREE.Group();
  rig.add(plug);

  // USB-A metal shield (12.0 × 4.5 mm cross-section, protruding +X from x = 0 to USBA_TONGUE_LEN)
  // with the two characteristic rectangular top latch apertures and blue USB 3.0 tongue insert!
  const usbaW = 12.0 * LAPTOP_MM;
  const usbaH = 4.5 * LAPTOP_MM;
  const shellWall = 0.45 * LAPTOP_MM;
  // Bottom, left, right metal shield plates:
  plug.add(makeBox(USBA_TONGUE_LEN, shellWall, usbaW, usbShellMetalMat, USBA_TONGUE_LEN / 2, -usbaH / 2 + shellWall / 2, 0));
  plug.add(makeBox(USBA_TONGUE_LEN, usbaH, shellWall, usbShellMetalMat, USBA_TONGUE_LEN / 2, 0, -usbaW / 2 + shellWall / 2));
  plug.add(makeBox(USBA_TONGUE_LEN, usbaH, shellWall, usbShellMetalMat, USBA_TONGUE_LEN / 2, 0, usbaW / 2 - shellWall / 2));

  // Top metal shield plate with the two iconic square latch holes punched out!
  const topShieldShape = makeRoundedRectShape(USBA_TONGUE_LEN, usbaW, 0.002);
  for (const hz of [-0.028, 0.028]) {
    topShieldShape.holes.push(makeRoundedRectPath(0.024, 0.022, 0.002, 0.012, hz));
  }
  const topShieldGeo = trackGeo(new THREE.ExtrudeGeometry(topShieldShape, { depth: shellWall, bevelEnabled: false }));
  topShieldGeo.rotateX(-Math.PI / 2);
  const topShieldMesh = new THREE.Mesh(topShieldGeo, usbShellMetalMat);
  topShieldMesh.position.set(USBA_TONGUE_LEN / 2, usbaH / 2 - shellWall, 0);
  plug.add(topShieldMesh);

  // Dark interior cavity + USB 3.0 SuperSpeed blue plastic insert inside lower half of plug!
  plug.add(makeBox(USBA_TONGUE_LEN - 0.004, usbaH - shellWall * 2.2, usbaW - shellWall * 2.2, darkCavityMat, USBA_TONGUE_LEN / 2, 0, 0));
  plug.add(
    makeBox(
      USBA_TONGUE_LEN - 0.002,
      (usbaH - shellWall * 2) * 0.48,
      usbaW - shellWall * 2.1,
      usb3BlueMat,
      USBA_TONGUE_LEN / 2,
      -usbaH * 0.22,
      0
    )
  );

  // Black USB-A overmold body (-USBA_BODY_LEN .. 0) with beveled edges and grip ridges.
  const usbaOvermoldW = 15.8 * LAPTOP_MM;
  const usbaOvermoldH = 7.8 * LAPTOP_MM;
  const usbaBodyMesh = new THREE.Mesh(
    trackGeo(new RoundedBoxGeometry(USBA_BODY_LEN, usbaOvermoldH, usbaOvermoldW, 3, 0.012)),
    overmoldMat
  );
  usbaBodyMesh.position.x = -USBA_BODY_LEN / 2;
  plug.add(usbaBodyMesh);

  // Tactile grip ridges across the top & bottom of the USB-A overmold.
  for (let i = 0; i < 4; i++) {
    const rx = -USBA_BODY_LEN * 0.44 - i * 0.024;
    plug.add(makeBox(0.011, usbaOvermoldH + 0.005, usbaOvermoldW * 0.68, cableJacketMat, rx, 0, 0));
  }

  // Tapered ribbed strain-relief collar (-USBA_BODY_LEN - USBA_BOOT_LEN .. -USBA_BODY_LEN).
  for (let i = 0; i < 3; i++) {
    const rFront = 0.036 - i * 0.0035;
    const rBack = 0.033 - i * 0.0035;
    const segLen = USBA_BOOT_LEN / 3;
    const collar = new THREE.Mesh(trackGeo(new THREE.CylinderGeometry(rFront, rBack, segLen * 0.88, 16)), cableJacketMat);
    collar.rotation.z = -Math.PI / 2;
    collar.position.x = -USBA_BODY_LEN - (i + 0.5) * segLen;
    plug.add(collar);
  }

  // --- 3C. Smooth ~4.2 mm matte-black cable tube resting naturally on the table ---
  const CABLE_RADIUS = 0.0235; // ~4.2 mm in scene scale
  const CABLE_SEGMENTS = 180;
  const CABLE_RADIAL = 14;
  let cableGeo: THREE.BufferGeometry = new THREE.BufferGeometry();
  const cable = new THREE.Mesh(cableGeo, cableJacketMat);
  rig.add(cable);

  // Subtle elongated contact shadow under the resting middle section of the cable.
  const cableShadowMat = makeShadowMat(0);
  const cableShadow = makePlane(1, 1, cableShadowMat);
  cableShadow.scale.set(3.2, 0.42, 1);
  cableShadow.position.set(-0.25, 0.0018, 0.72);
  rig.add(cableShadow);

  let curve: THREE.CatmullRomCurve3 | null = null;
  const lastTail = new THREE.Vector3(Infinity, 0, 0);

  const pulses = Array.from({ length: 4 }, () => {
    const s = makeGlowSprite(0x8cd8ff);
    s.scale.setScalar(0.22);
    rig.add(s);
    return s;
  });

  // Coordinate helpers inside the rig.
  const laptopToRig = (v: THREE.Vector3) => v.clone().applyQuaternion(laptop.quaternion).add(laptop.position);
  const driveToRig = (v: THREE.Vector3) => v.clone().applyQuaternion(drive.quaternion).add(drive.position);
  const plugAxis = new THREE.Vector3(1, 0, 0).applyQuaternion(laptop.quaternion);
  const driveAxis = new THREE.Vector3(1, 0, 0).applyQuaternion(drive.quaternion);
  const cableStart = driveToRig(MICRO_TAIL);
  const tableRestY = CABLE_RADIUS + 0.004;

  function buildCable(tail: THREE.Vector3) {
    if (tail.distanceToSquared(lastTail) < 1e-8 && curve) return;
    lastTail.copy(tail);
    const start = cableStart;

    // Monotonic kink-free catenary: step out of Micro-B (p1) and USB-A boot (p4) along their
    // connector axes first, then place the table-resting belly points strictly between p1 and p4
    // so X never overshoots or forms an S-hook in either hover or seated states.
    const p1 = start.clone().addScaledVector(driveAxis, 0.34).add(new THREE.Vector3(0, -0.1, 0.05));
    const p4 = tail.clone().addScaledVector(plugAxis, -0.32);
    p4.y = Math.max(tableRestY + 0.024, tail.y - 0.015);

    const mid = (f: number) => p1.clone().lerp(p4, f);
    const p2 = mid(0.34).setY(tableRestY + 0.004).add(new THREE.Vector3(0, 0, 0.28));
    const p3 = mid(0.7).setY(tableRestY).add(new THREE.Vector3(0, 0, 0.22));

    curve = new THREE.CatmullRomCurve3([start, p1, p2, p3, p4, tail], false, "centripetal");
    const nextGeo = new THREE.TubeGeometry(curve, CABLE_SEGMENTS, CABLE_RADIUS, CABLE_RADIAL, false);
    cableGeo.dispose();
    cableGeo = nextGeo;
    cable.geometry = cableGeo;
  }

  // ===========================================================================
  // 4. ANIMATION LOOP & PUBLIC API
  // ===========================================================================

  let connectAt = mode === "running" ? -Infinity : Infinity;
  let raf = 0;
  let begin = 0;
  const offset = mode === "running" || still ? 20 : 0;

  const hover = new THREE.Vector3();
  const seat = new THREE.Vector3();
  const plugPos = new THREE.Vector3();
  const tail = new THREE.Vector3();
  const tangent = new THREE.Vector3();
  const xAxis = new THREE.Vector3(1, 0, 0);

  const frame = (now: number) => {
    if (!begin) begin = now;
    const t = (now - begin) / 1000 + offset;
    const motion = still ? 0 : 1;

    // Measure on-screen bounding box every frame (CSS transform scales the 1920×1080 console surface).
    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(1, Math.round(rect.width * dpr));
    const h = Math.max(1, Math.round(rect.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
    }

    const dolly = easeOut(span(t, 0, 2.8));
    camera.position.set(0, 3.84 - dolly * 0.28, 9.75 - dolly * 1.05);
    camera.lookAt(lookAt);
    rig.rotation.y = Math.sin(t * 0.32) * 0.034 * motion;

    // 1. Disk slides cleanly along the enclosure's long axis into the SATA socket (0.2–1.5s).
    const diskIn = easeOut(span(t, ...DISK_IN));
    disk.position.set(DISK_SEATED_X - DISK_TRAVEL * (1 - diskIn), DISK_SEATED_Y, 0);

    // 2. Laptop lid opens about the hinge axis to 112° (0.45–1.95s).
    lidPivot.rotation.x = -LID_OPEN_ANGLE * easeInOut(span(t, ...LID_OPEN));

    // 3. Screen fades on (1.45–2.05s) and 4. Cyan keyboard backlight fades on (1.7–2.4s).
    const screenOn = easeOut(span(t, ...SCREEN_ON));
    const keysOn = easeOut(span(t, ...KEYS_ON));
    keyTopMat.emissiveIntensity = 1.45 * keysOn;
    wellBacklightMat.emissiveIntensity = 1.35 * keysOn;
    translucentKeyMat.emissiveIntensity = 0.85 * keysOn;

    // 5–7. Cable grows out (1.85–2.9s), plug hovers & bobs until connect(), then seats over 0.55s.
    const bob = Math.sin((t - WAITING_AT) * 2.4) * 0.032 * clamp01((t - WAITING_AT) / 0.6) * motion;
    hover.copy(PLUG_HOVER).setY(PLUG_HOVER.y + bob);
    seat.copy(PLUG_SEATED);
    const startInsert = Math.max(connectAt, WAITING_AT);
    const inserted = easeInOut(span(t, startInsert, PLUG_IN));
    plugPos.copy(laptopToRig(hover.lerp(seat, inserted)));
    tail.copy(plugPos).addScaledVector(plugAxis, PLUG_TAIL);
    buildCable(tail);

    const grow = easeInOut(span(t, ...CABLE_OUT));
    cable.geometry.setDrawRange(0, Math.floor(grow * CABLE_SEGMENTS) * CABLE_RADIAL * 6);
    cable.visible = grow > 0.001;
    plug.visible = grow > 0.02;
    cableShadowMat.opacity = 0.48 * easeOut(clamp01((grow - 0.25) / 0.65));

    if (curve && grow < 1) {
      curve.getPointAt(grow, plugPos);
      curve.getTangentAt(grow, tangent);
      plug.quaternion.setFromUnitVectors(xAxis, tangent);
      plugPos.addScaledVector(tangent, -PLUG_TAIL);
    } else {
      plug.quaternion.copy(laptop.quaternion);
    }
    plug.position.copy(plugPos);

    // Port waiting pulse, connection flash, blue case LED & disk activity, and cable data pulses.
    const connected = t >= startInsert + PLUG_IN;
    const since = t - (startInsert + PLUG_IN);
    const waiting = t >= WAITING_AT && !connected ? clamp01((t - WAITING_AT) / 0.5) : 0;
    const beat = 0.5 + 0.5 * Math.sin(t * 3.4);
    portGlow.material.opacity = waiting * (0.36 + 0.46 * beat);
    portGlow.scale.setScalar(0.4 + 0.14 * beat * motion);

    const burst = connected && mode === "connect" ? clamp01(since / 0.7) : 1;
    flash.material.opacity = burst < 1 ? (1 - burst) * 0.95 : 0;
    flash.scale.setScalar(0.28 + burst * 1.65);

    const activity =
      mode === "running"
        ? 0.52 + 0.48 * Math.round(0.5 + 0.5 * Math.sin(t * 17 + Math.sin(t * 5.3) * 3))
        : 1;
    const ledOn = connected ? clamp01(since / 0.25) * (still ? 1 : activity) : 0;
    ledMat.emissiveIntensity = ledOn * 3.2;
    ledGlow.material.opacity = ledOn * 0.82;
    ledPointLight.intensity = ledOn * 1.15;

    const screenFlash = connected && mode === "connect" ? 1 + 0.32 * (1 - burst) : 1;
    screenMat.color.setScalar(screenOn * screenFlash);

    pulses.forEach((pulse, i) => {
      if (!connected || still || !curve) {
        pulse.visible = false;
        return;
      }
      const u = (since * 0.42 + i / pulses.length) % 1;
      curve.getPointAt(u, pulse.position);
      pulse.visible = true;
      pulse.material.opacity = Math.sin(Math.PI * u) * 0.9 * clamp01(since / 0.4);
    });

    renderer.render(scene, camera);
    raf = requestAnimationFrame(frame);
  };
  raf = requestAnimationFrame(frame);

  return {
    connect() {
      if (connectAt !== Infinity) return;
      connectAt = begin ? (performance.now() - begin) / 1000 + offset : 0;
    },
    dispose() {
      cancelAnimationFrame(raf);
      cableGeo.dispose();
      for (const g of geometries) g.dispose();
      for (const m of materials) m.dispose();
      for (const t of textures) t.dispose();
      scene.traverse((object) => {
        if (object instanceof THREE.Mesh || object instanceof THREE.Sprite || object instanceof THREE.InstancedMesh) {
          object.geometry.dispose();
          const mats = Array.isArray(object.material) ? object.material : [object.material];
          for (const mat of mats) mat.dispose();
        }
      });
      pmrem.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
    },
  };
}
