# Console+ Frontend — Notes for the Rust Backend Developer

The Svelte 5, TypeScript, and Vite frontend lives in `src`. The native game launcher and system integrations live in `src-tauri`.

---

## 1. Contract & API Boundary

- **Types (`src/lib/types.ts`)**: Matches the `SHARED CONTRACT` verbatim (`Game`, `MediaApp`, `SystemStatus`, `NowPlaying`, `Settings`, `FoundGame`). Ensure your Rust structs use `#[serde(rename_all = "camelCase")]`.
- **Single Gateway (`src/lib/api.ts`)**: Every `invoke()` and `listen()` call in the entire frontend goes exclusively through `src/lib/api.ts`. Zero UI components import `@tauri-apps/api`.
- `npm run dev` opens the browser preview with six sample games, simulated controller and system status, and the game launch and resume cycle.
- `npm run tauri dev` runs the native launcher against your installed library. Set `VITE_MOCK=1` to preview the sample library inside the native window.

---

## 2. Exact Tauri Command Argument Keys

Tauri v2 deserializes `#[tauri::command]` parameters by name from the JSON payload passed to `invoke(cmd, args)`. `src/lib/api.ts` sends these exact parameter names matching the contract:

| Command | Rust Signature Parameter(s) | JSON Payload Sent by `api.ts` |
| --- | --- | --- |
| `get_games` | *(none)* | *(none)* |
| `add_game` | `game: NewGame` (`Omit<Game, "id" \| "playtimeMinutes">`) | `{ game }` |
| `update_game` | `game: Game` | `{ game }` |
| `remove_game` | `id: String` | `{ id }` |
| `launch_game` | `id: String, keyboard: Option<bool>` | `{ id, keyboard }` |
| `fetch_art` | `id: String` | `{ id }` |
| `get_media_apps` | *(none)* | *(none)* |
| `launch_media_app` | `id: String` | `{ id }` |
| `get_system_status` | *(none)* | *(none)* |
| `set_volume` | `value: u8` (clamped `0..=100`) | `{ value }` |
| `media_control` | `action: String` (`"play" \| "pause" \| "next" \| "prev"`) | `{ action }` |
| `power_action` | `action: String` (`"sleep" \| "restart" \| "shutdown" \| "exitToDesktop"`) | `{ action }` |
| `get_settings` | *(none)* | *(none)* |
| `save_settings` | `s: Settings` | `{ s }` |

> **Local File Artwork URLs (`Game.art`)**: When returning local filesystem paths for `grid`, `hero`, or `logo` (e.g. cached SteamGridDB images in `~/.local/share/consoleplus/art/...`), return URLs consumable by the WebView (either via Tauri's `asset://localhost/...` protocol with `assetProtocol` enabled in `tauri.conf.json`, or a local loopback asset scheme).

---

## 3. Backend Events (`app_handle.emit(...)`)

`src/lib/state/deck.svelte.ts` subscribes to all 6 contract events on startup via `listen_event(...)` in `src/lib/api.ts`:

1. **`"game:started"`** → `{ id: string }`
   - **Critical performance hook**: Immediately unmounts animated Home/Overlay subtrees, mounts the static zero-animation `RunningSuspend.svelte` screen, cancels the browser Gamepad `requestAnimationFrame` loop, pauses clock timers, and suspends the Web Audio `AudioContext`.
2. **`"game:exited"`** → `{ id: string, sessionMinutes: number }`
   - Restores the full Home shell and focus memory, increments `playtimeMinutes` and `lastPlayed` on the game in UI state, resumes audio/input, and displays a session-summary toast.
3. **`"input:button"`** → `{ button: ControllerButton, pressed: boolean }`
   - Authoritative controller input stream (e.g., from `gilrs` / `evdev`).
   - Whenever `"input:button"` events arrive, `src/lib/input.svelte.ts` automatically suppresses its browser `navigator.getGamepads()` fallback for 5 seconds so presses never double-fire.
   - Edge handling: send `{ button, pressed: true }` on press and `{ button, pressed: false }` on release (the frontend handles directional auto-repeat cleanly).
4. **`"system:status"`** → `SystemStatus`
   - Updates TopBar battery indicator and Control Center Network / Volume / Battery / Controller telemetry live.
5. **`"media:nowPlaying"`** → `NowPlaying` (`{ title, artist?, art?, playing } | null`)
   - Driven via `playerctl` / MPRIS D-Bus on Arch Linux; updates both the Media tab's `NowPlayingCard` and Control Center's Music card.
6. **`"drive:gameFound"`** → `FoundGame` (`{ title, path, suggestedCmd }`)
   - Triggers a top-right toast: `"New game found: <title>. Add to Home?"` with controller-accessible **Add (`□`)** and **Ignore (`△`)** actions. Selecting **Add** calls `add_game(...)`.

---

## 4. Frontend Directory & PS5 Choreography Map

- The console surface fills the window. Controls scale uniformly from a 1920 × 1080 reference, and a 1920 × 1200 display has 120 extra design pixels of vertical layout. The header starts at 92 design pixels and the selected ribbon tile at 172.
- `src/lib/graphics` draws the overhead lighting, reflected light and moving apertures. The wake medallion and its two expanding rings are live UI elements. `public/console` contains dashboard artwork. The interactive profile selection starts the ribbon sweep at 2.41 seconds, expands the selected tile at 3.29 seconds and reveals Explore at 3.81 seconds.
- `src/lib/types.ts` — Exact contract types
- `src/lib/api.ts` — Tauri `invoke`/`listen` + `VITE_MOCK=1` simulator
- `src/lib/sound.ts` — Pure Web Audio API crystalline PS5 UI soundscape (`playBootChime`, `playLoginToHome`, `playMove`, `playTab`, `playSelect`, `playBack`, `playControlCenter`, `playLaunch`, `playNotify`)
- `src/lib/focus.svelte.ts` — Spatial 2D focus manager (`use:focusable` action, zone links, per-zone/scope memory)
- `src/lib/input.svelte.ts` — Unified `"input:button"` + Gamepad API fallback + keyboard dev bindings (`Arrows`, `Enter`=✕, `Esc`=○, `Q/E`=L1/R1, `O`=Options, `` ` ``/`P`/`F12`=PS)
- `src/lib/state/deck.svelte.ts` — Reactive Svelte 5 rune store including `homeIntroPhase` (`pre → sweep → expand → ready`), directional `tabSlideDir`, and vertical `hubScrolled` dive state
- `src/lib/components/` — PS5 screen & overlay modules (`boot/`, `common/`, `layout/`, `home/`, `media/`, `overlays/`)
