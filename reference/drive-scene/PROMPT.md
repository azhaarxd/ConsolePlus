# Task: rebuild the 3D drive scene in Console+ with high-quality, accurate models

## Context

Console+ (`/home/azhaar/ConsolePlus`) is a PS5-style fullscreen game launcher for Arch Linux + Hyprland, built with
Svelte 5 + TypeScript + Vite on a Tauri v2 (Rust) backend. Three.js r187 is a dependency.

Some games are installed on an external USB hard disk. When one of them is launched, Console+ shows a 3D scene
of the user's **real devices**: their **laptop**, their **2.5" hard disk inside a clear USB case**, and the **USB
cable** between them. The current models are simple boxes and look low quality. Rebuild them so they look like
premium product renders of the user's actual devices (Apple/Sony product-shot quality), while keeping the scene's
behaviour and API exactly as they are.

Files involved:
- `src/lib/graphics/driveScene.ts`: the whole scene (models, materials, lights, camera, animation). **Rewrite this.**
- `src/lib/components/drive/DriveStage.svelte`: lazy-loads the scene into a canvas. Do not change its contract.
- `src/lib/components/drive/DrivePrompt.svelte`: the full-screen "Connect MyDrive" prompt (stage area 1640×600
  CSS px in a 1920×1080 design space).
- `src/lib/components/boot/LaunchTransition.svelte`: the small "Playing from MyDrive, don't unplug" card (scene
  area 520×208 CSS px).

## Reference photos (study all of them before modelling)

All in `reference/drive-scene/`:
1. `01-hdd-in-clear-case-top.jpg`: the disk's label side, inside the clear case. The bridge board and SATA
   connector are at the right end.
2. `02-hdd-in-clear-case-bottom-pcb-AI-enhanced.png`: the disk's PCB side inside the case. This one is
   AI-enhanced, so treat its fine detail as approximate.
3. `03-clear-case-port-end-microB.jpg`: the case's short end, with the USB 3.0 Micro-B port and a small round
   LED/hole.
4. `04-cable-usb3-microB-plug.jpg`: the cable's USB 3.0 Micro-B plug (the wide, two-part connector).
5. `05-laptop-open-keyboard-top.jpg`: the keyboard deck, backlight off.
6. `06-laptop-keyboard-backlight-cyan.jpg`: the keyboard with its cyan/turquoise backlight on.
7. `07-laptop-lid-closed-top-drive-connected-left.jpg`: the closed lid from above, with the drive and cable on the
   left.
8. `08-laptop-open-side-view-drive-connected-left.jpg`: three-quarter view of the open laptop, with the cable going
   into its left side.

## The devices: model them precisely

Use real-world proportions. Look up official spec sheets for exact dimensions where you can, and say in a comment
which numbers came from a spec sheet and which you estimated from the photos. **Do not put any brand logos or
trademarks on the models** (no ASUS, WD, Intel or NVIDIA marks). Replace them with neutral shapes of the same size
and colour, so the devices are still recognisable.

### Laptop: ASUS Vivobook 16 class (model V3607VU), 16" 16:10, 1920×1200
- Overall roughly 36 × 25 × 2 cm. Confirm against the V3607VU spec sheet.
- Colour: dark charcoal grey with a slight cool/purple tint, matte, finely textured. Match the photos, not a generic
  grey.
- **Base:**
  - Thin chassis with softly rounded corners and chamfered edges.
  - Slight wedge if the spec or photos show one.
  - Rubber feet underneath.
- **Hinge:** two hinge barrels at the back corners, with the lid pivoting around them (see photo 05). The lid's
  rotation pivot must sit exactly on the hinge axis.
- **Lid:**
  - Thin, with a plain matte outer face (no logo).
  - Inside: a glossy black panel with thin side and top bezels, a thicker bottom chin, and a small webcam dot in
    the top bezel.
- **Keyboard:** full size with a numeric keypad.
  - Chiclet keys sit in a recessed keyboard well.
  - Layout, from photo 05:
    - function row with small keys
    - half-height up/down arrows
    - power button at the top-right corner
  - Real per-key geometry: individual keycaps with slight bevels, not a flat texture.
  - The backlight is **cyan/turquoise** (photo 06). It glows through the legends, with a soft bleed around each
    key's edge. Make it emissive so it can fade from off to on.
- **Touchpad:** large, with a subtle edge highlight. Centred under the letter keys, not under the whole deck
  (photo 05).
- **Stickers:** two small stickers at the front-left of the palm rest, as plain blue and dark rectangles with no
  logos.
- **Ports on the left side:** model them from photos 07/08 and the spec sheet. There must be a **USB-A port**,
  because that's where the drive cable plugs in. The plug must line up with it exactly when seated.
- **Screen:** emissive and unaffected by tone mapping. Show a dark navy gradient with a white PlayStation-style logo
  (use the existing `PS_LOGO` path from `src/lib/graphics/psLogo.ts`, which the current code already draws onto a
  canvas texture).

### Hard disk: 2.5" SATA laptop drive (WD Blue 500 GB, WD5000LPCX, 7 mm thick)
- Standard 2.5" form factor: about 100 × 69.85 × 7 mm. Confirm against the 2.5" drive standard.
- **Top cover:**
  - Brushed aluminium, with screws at the four corners.
  - A white/silver label with a **blue vertical band** along the connector end (photo 01).
  - A bare-metal circle over the spindle area.
  - The label gets neutral placeholder text blocks and a barcode, with no brand names.
- **Bottom:** a green PCB with chips, a few components, and a foil sticker area (photo 02).
- **Connector end:** the SATA data and power connectors.

### Clear USB 3.0 enclosure (the "capsule")
- Clear, glass-like polycarbonate shell with rounded edges, slightly bigger than the disk. Measure it relative to
  the disk in photo 01.
- At one short end, a **black bridge PCB** with:
  - the SATA socket the disk plugs into
  - the **USB 3.0 Micro-B port** (photo 03)
  - a small **status LED**, which glows blue when connected
- The material must read as real clear plastic: use `MeshPhysicalMaterial` with transmission, IOR around 1.5,
  thickness, clearcoat, subtle attenuation, and visible edge highlights and refraction of the disk inside. The disk
  and the PCB must be clearly visible through it.

### Cable: USB 3.0 Micro-B to USB-A, black
- **Micro-B end:** the wide, split USB 3.0 Micro-B metal tongue with a black overmold (photo 04). It is always
  plugged into the case.
- **USB-A end:**
  - metal shell with the correct USB-A proportions
  - black overmold with grip ridges
  - strain relief
  - a blue tongue insert, which is the USB 3.0 convention (the user hasn't photographed this end)
- **Cable body:**
  - smooth tube, about 4 mm diameter in scale
  - matte black with a soft sheen
  - natural sag, resting on the table in the middle
  - no kinks, and no clipping through the devices or the table

## Scene look

- **Composition** (keep it):
  - hard disk in its case on the **left**, tilted towards the camera
  - laptop on the **right**, angled slightly so its left side (with the ports) faces the centre
  - cable in the **centre**
  - transparent canvas background (the page draws a dark navy PS5-style gradient behind it)
  - everything must fit both the 1640×600 prompt and the 520×208 card, with sensible margins
- **Lighting:** a premium product-shot look.
  - soft key light
  - cool **blue rim light**, PS5 style
  - subtle fill
  - an environment map for reflections (`RoomEnvironment` through `PMREMGenerator` is fine, or a small bundled HDR)
  - soft contact shadows under each object (baked shadow planes or a shadow map, whichever looks better)
- **Rendering:** ACES Filmic tone mapping and the sRGB output colour space.
  - The laptop must stay **dark charcoal**: an earlier version looked washed-out light blue because the hemisphere
    light, environment reflections and grazing-angle Fresnel were too strong.
  - Use a small DPR cap.
  - Antialiasing must be on.

## Behaviour you must keep exactly

Keep the public API of `src/lib/graphics/driveScene.ts`:

```ts
export type DriveSceneMode = "connect" | "running";
export interface DriveScene { connect(): void; dispose(): void; }
export function createDriveScene(canvas: HTMLCanvasElement, options: { mode: DriveSceneMode; still?: boolean }): DriveScene;
```

**"connect" mode** timeline (seconds; keep these timings, which are defined as constants in the current file):
1. 0.2–1.5: the bare disk slides into the clear case along its long axis and seats into the bridge board's SATA
   socket.
2. 0.45–1.95: the laptop lid opens from closed to about 112°, rotating about the hinge axis.
3. 1.45–2.05: the screen fades on.
4. 1.7–2.4: the keyboard backlight fades on.
5. 1.85–2.9: the cable grows out of the case's Micro-B plug along its path, with the USB-A plug riding its tip, and
   ends **hovering just outside the laptop's USB-A port**.
6. Waiting: the plug bobs gently and the port glows with a pulse.
7. When `connect()` is called (as soon as the cable is out, if it was called earlier):
   - the plug slides into the port over 0.55 s
   - a small flash appears at the port
   - the case LED turns on
   - a few glowing pulses travel along the cable from drive to laptop, and keep doing so

**"running" mode:** everything is already connected from the first frame. Data pulses run along the cable and
the case LED flickers like disk activity.

**`still: true`** (the user turned effects off): start at the final state, with no sway, bob or pulses.

**General:**
- Gentle idle sway of the whole rig and a slow camera dolly-in at the start, as now.
- Measure the canvas with `getBoundingClientRect()` every frame and resize the renderer when it changes. The
  app's 1920×1080 console surface is scaled with a CSS transform, so `clientWidth` is wrong.
- `dispose()` must free everything: cancel the animation frame; dispose every geometry, material, texture, the
  PMREM generator and the renderer; then call `renderer.forceContextLoss()`. The scene may be created and
  destroyed many times.

## Constraints

- **Performance:** steady 60 fps on an Intel Raptor Lake iGPU **and** an RTX 4050 laptop GPU, inside WebKitGTK
  (Tauri). Budget:
  - under about 250k triangles in total
  - textures 2K or smaller
  - total new assets under about 6 MB
  - instance repeated parts like keycaps (`InstancedMesh`)
- **Assets:**
  - You may build the geometry in code (extrusions with bevels, lathes, instanced keycaps, canvas-drawn textures),
    or ship `.glb` models with KTX2/meshopt or Draco compression.
  - If you ship models, put them under `public/models/drive-scene/` and load them with `GLTFLoader`. Bundle any
    decoders locally; the app runs offline, so **no CDN URLs**.
  - Blender is **not** installed on this machine.
- **Loading:** the scene module stays lazily loaded (it's imported dynamically by `DriveStage.svelte`). Don't
  import Three.js from anywhere that loads at app startup.
- **Dependencies:** none besides `three` and its addons.
- **Verify:**
  1. Run `npm run check` (must report 0 errors and 0 warnings).
  2. Run `npm run build`.
  3. Preview in the browser with `npm run dev`. The browser preview runs in mock mode: open it, go to the home
     screen, launch **"Grand Theft Auto: San Andreas"**, and the "Connect MyDrive" prompt appears.
  4. The mock drive connects about 7 s after the first launch attempt, so you see the plug-in. The game then
     launches and the "Playing from MyDrive" card shows the running scene.
  5. Check both sizes and all phases.
- **Do not launch or open the Tauri app** (the user's rule). If a release build is needed, run
  `npm run tauri build -- --no-bundle` and leave it at that.
- Don't change the Rust backend, the drive-detection logic, or the prompt and card layouts, except for small
  spacing tweaks if the new models need them.

## Done when

- Side by side with the reference photos, someone would recognise their own laptop, their clear drive case with
  the blue-and-silver labelled disk, and their black Micro-B cable.
- The clear case looks like real plastic, the laptop is dark charcoal with a cyan keyboard glow, and edges have
  realistic bevels and highlights.
- Every animation phase above still works in both modes, at both sizes, at 60 fps, with clean disposal.
