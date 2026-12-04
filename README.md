# Console+

Console+ is a fullscreen game launcher for Arch Linux and Hyprland. Its Tauri 2 backend uses the local desktop session for game launches, controller input, audio, networking, battery status, and media controls.

Console+ was previously called PlayDeck. On its first start it moves PlayDeck's data to the new locations: `~/.local/share/playdeck`, `~/.config/playdeck` and `~/.cache/playdeck` become `…/consoleplus`, the database becomes `consoleplus.sqlite3`, and saved UI preferences carry over. Close PlayDeck first (`pkill -x playdeck`); Console+ refuses to start while it is still running, so the database is never moved while in use. The Arch package replaces the `playdeck` package.

## Install on Arch

Install the build dependencies. Arch's `sdl2` dependency can be provided by `sdl2-compat`.

```sh
sudo pacman -S --needed base-devel rust nodejs npm pkgconf gtk3 webkit2gtk-4.1 libayatana-appindicator librsvg sqlite sdl2-compat bluez python-gobject
```

Build the native package from the project checkout.

```sh
cd packaging/arch
makepkg -si
```

Launch **Console+** from the app menu or run `consoleplus --toggle`. Invoke the same command again to hide or restore its window. **Exit to Desktop** in Control Center also hides the window.

On the wake screen, press PS, press Enter, or click. Choose a local Console+ profile to enter Home. The arrow keys move focus, Enter selects, Esc goes back, O opens Options, and Q/E switch between Games and Media. Tap P for Control Center or hold P to return home.

For a browser preview with a sample library, run `npm run dev` and open the local address printed by Vite. For native development and a release build, run these from the project root.

```sh
npm ci
npm run tauri dev
npm run tauri build
```

The release executable is `src-tauri/target/release/consoleplus`. The Tauri build also produces a Debian bundle under `src-tauri/target/release/bundle/deb/`. On Arch, use the native package for installation. If you installed Rust with rustup, make sure your shell includes `~/.cargo/bin` in `PATH`.

## Game library

- **God of War III Remastered.** Install Gow3Arch and open its launcher once to select and save your game dump. Console+ uses `gow3 --play` to launch the saved setup directly without opening the Gow3Arch launcher window. You can change that command in **Settings → Games** if you use a custom setup.
- **Lutris.** Installed titles are imported from the Lutris database, with `lutris -l -j --installed` as the native CLI fallback.
  - Native entries launch as `lutris lutris:rungameid/<id>`.
  - If native Lutris is already open, Console+ starts the URI in a private D-Bus session so the launch stays in its tracked cgroup. Games that depend on host-session portals may need Lutris closed before launch.
  - Console+ tracks processes created by the launch. A game delegated to an already running external launcher can be outside the cgroup.
- **Steam.** Installed games are read from every library in `libraryfolders.vdf` (native Steam and the Flatpak), with play time from each account's `localconfig.vdf`. Proton, the Steam Linux Runtimes, redistributables and SteamVR are left out.
  - Games start through the client (`steam -silent steam://rungameid/<id>`) and are followed by their window class, `steam_app_<id>`.
  - If Steam isn't running, Console+ starts the client on its own first, so closing a game never closes Steam.
  - The performance overlay isn't loaded into Steam games, because the game starts inside the Steam client. Use `mangohud %command%` in the game's Steam launch options instead.
- **Emulated games.** Console+ adds a game for each ROM that an installed emulator can play.
  - Known emulators, native or Flatpak: RetroArch (with the cores you have), Dolphin, PCSX2, DuckStation, PPSSPP, RPCS3, Ryujinx, Cemu, melonDS, mGBA and Azahar.
  - ROM folders: `~/ROMs`, `~/roms`, `~/Emulation/roms` (EmuDeck's layout), `~/Games/ROMs`, Dolphin's game folders, `ROMs` on mounted drives, and folders you add in **Settings → Game Library Sources**.
  - A ROM's console comes from the folder it's in (`gba`, `snes`, `psx`, `ps2`…), or from an extension only one console uses. Multi-disc games are played through their `.m3u` or `.cue`, and PlayStation 3 games are folders.
  - Titles drop tags such as `(USA)` and `[!]`. IDs come from the ROM's path, so a game keeps its play time across rescans.
  - **Settings → Game Library Sources** chooses the emulator for each console and rewrites the commands of games already added.
  - A Flatpak emulator can only read folders it was given. The settings page shows which folders it can't read, and can grant read-only access (`flatpak override --user --filesystem=<folder>:ro`) when you confirm.
- **Cloud gaming.** The **Cloud Gaming** tile on Home opens GeForce NOW, Xbox Cloud Gaming, Amazon Luna or Boosteroid.
  - GeForce NOW and Xbox open in their own app when one is installed (the GeForce NOW Flatpak, or Greenlight). Otherwise they open as a web app in your browser, with a separate profile per service so each keeps its sign-in.
  - **Add a Game** puts a cloud title in the library from its link. It opens straight into the game and is followed by the service's window class.
- **Refreshing.** Console+ looks for new Lutris, Steam and emulated games every 30 seconds while the library is open, or straight away with **Look for New Games Now**. Imports only add games: one you remove stays removed, and one that disappears keeps its play time until you remove it.
- **Gamescope.** Install it with `sudo pacman -S gamescope` if you want it. Enable it per game and enter its arguments in the game editor, for example `-W 1920 -H 1080 -f`. Console+ passes the game as the wrapped command.
- **External drives.** Mount a drive using your file manager or udisks2. Console+ looks for native executables, launch scripts and Windows executables in traditional Wine and Lutris-style layouts. Choose **Add** on a discovery notification to save the entry. Check the suggested executable in Settings if a folder contains several. Discovered Wine commands use `wine` from your PATH. Edit the command if the game requires a different runner.

Launch commands use shell-style argument quoting. For pipelines or variable expansion, point Console+ at a script, or configure an explicit shell such as `sh -lc 'exec "$HOME/bin/launch-game"'`. For games started through a custom script, any background children in the game's systemd user cgroup count toward that session.

Console+ keeps SQLite data in `~/.local/share/consoleplus/consoleplus.sqlite3` and tracks elapsed time at millisecond precision. The UI reports whole minutes. XDG data and cache overrides are honored.

## Statistics and achievements

Codex contributed the session statistics and achievement tracking in milestone M6.

Home shows pinned games first, then the rest of the library, most recently played first in each group. Choose **Statistics** under a game for its session count, average, longest session and first and last play dates. Choose **All games**, or open **Statistics** on the Game Library tile, for your current streak and five most-played games.

The chart covers 30 local dates. Sessions spanning midnight contribute to each date in proportion to the time spent on it. Imported playtime counts toward lifetime totals. Daily minutes, streaks and Console+ milestones use sessions recorded by Console+. A streak continues through today if you played yesterday.

- **Console+ milestones.** Each game has six trophies. Finish a first session, record 1, 10 and 50 hours, finish a three-hour session, and play on seven different dates. The library awards two more for playing 10 games and recording 100 hours. Existing sessions count when you upgrade. New unlocks appear when a session ends.
- **Steam.** In **Settings → Achievements**, enter a Steam Web API key. Console+ uses the most recent local Steam login to read achievements for installed Steam games. Game details must be visible to that account's API request. Steam supplies the names, icons and global unlock percentages.
- **RetroAchievements.** Enter your username and Web API key on the same page. Console+ matches Game Boy, Game Boy Color, Game Boy Advance, Mega Drive, SNES and NES cartridges by MD5, accounting for SNES copier and iNES headers. It falls back to a unique title on the same console. Set a ROM's game ID on this page to override matching, or clear it to match automatically.
- **Sync and trophy level.** Saving account details starts a sync. **Sync Achievements** refreshes on demand. Startup checks at most once per 24 hours. Progress is cached in SQLite and remains available offline. Provider achievements use bronze in the Console+ cabinet. Bronze, silver, gold and platinum earn 15, 30, 90 and 300 points respectively, with a level every 60 points starting at level 1.

## Artwork

Create an API key on the [SteamGridDB preferences page](https://www.steamgriddb.com/profile/preferences/api). In Console+, open **Settings → SteamGridDB**, paste the key, and choose **Save Key**. Use **Fetch Art** from the game editor or **Fetch Artwork** from the game's menu. Downloaded grid, hero, and logo images are cached under `~/.cache/consoleplus/art/`.

For personal artwork, paste an absolute path, a `~/` path or a local `file:` URL into the corresponding game editor field. Console+ copies the image into its cache and uses it in preference to a SteamGridDB download. Supported formats are PNG, JPEG, WebP, and GIF up to 20 MiB. Back up the artwork cache with the database if you want to retain custom copies.

## Hyprland and rendering

This system uses Hyprland 0.57 and a Lua configuration. Copy [the Lua snippet](integration/consoleplus-hyprland.lua) into your Hyprland config directory and include it from `hyprland.lua`.

```lua
require("consoleplus-hyprland")
```

For a hyprlang `hyprland.conf`, see [the conf snippet](integration/consoleplus-hyprland.conf). Copy its rules and bind into your config or source it. Both examples bind **Super+P** (`Meta+P`) and match the `consoleplus` window class. Console+ uses its fullscreen setting on open and restores fullscreen when a game exits. Uncomment the fullscreen rule if you want Hyprland to force it at window creation.

Console+ prefers native Wayland on a Wayland session and preserves a user-supplied `GDK_BACKEND`. Start with stock WebKitGTK rendering. If the window is black or flickers, close Console+ and try the application-specific DMA-BUF override.

```sh
CONSOLEPLUS_WEBKIT_DMABUF=0 consoleplus --toggle
```

This sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` before WebKit starts. You can put the prefix in the Hyprland bind if it helps. On a hybrid laptop, to test NVIDIA PRIME offload for Console+ itself, start a fresh process with `__NV_PRIME_RENDER_OFFLOAD=1 __GLX_VENDOR_LIBRARY_NAME=nvidia`. For games, set their graphics environment in the game editor.

### Dedicated session

Install the Arch package, Hyprland 0.57 or newer, SDDM, hypridle, hyprlock, and the Hyprland and GTK desktop portals. Select **Console+** under SDDM’s session chooser and sign in with your Linux account. The profile picker inside Console+ selects a local profile. Use **Control Center → Power → Sign out to SDDM** or **Ctrl+Alt+Esc** to return to SDDM.

The session supervises the packaged shell. After a crash, the shell reattaches to a game if its registered systemd unit is active and a mapped window on this compositor belongs to that unit. **Super+P** or the controller’s PS, Guide or Home button returns to Console+ from an app or game.

The animated SDDM theme is optional. To enable or remove it after installing the package, run the corresponding command. SDDM applies the change at its next start.

```sh
sudo sh /usr/share/doc/consoleplus/sddm-theme/install.sh
sudo sh /usr/share/doc/consoleplus/sddm-theme/install.sh remove
```

### Session controls

- **Network** scans for Wi-Fi, activates NetworkManager profiles, and joins WPA-Personal networks. New passphrases are passed directly to NetworkManager for the current connection. Saved profiles are managed by NetworkManager.
- **Accessories** discovers Bluetooth controllers and prompts for any confirmation requested by BlueZ. The most recently connected controller is used by the automatic reconnect helper.
- **Sound and Screen** selects WirePlumber audio devices, verifies microphone mute, and sets visual effects to System, Full, Reduced, or Off. System follows the operating system’s motion preference.
- **Desktop Apps and Windows** lists freedesktop applications and mapped Wayland and XWayland windows. Open it from Settings or the Control Center switcher.
- **Displays** previews a compositor layout for 15 seconds. Keeping the layout saves it for the current compositor session. Unconfigured displays start in their preferred mode.
- **Notifications** includes a desktop inbox and Do Not Disturb. Screen sharing uses the Hyprland portal. The GTK portal handles file dialogs.

## Desktop integrations

- **Controllers.** PlayStation, Xbox, Nintendo and other gamepads work. Prompts show the connected pad's own labels (✕○□△, A/B/X/Y, Nintendo's A/B/X/Y in their places, or position dots for others), and on Nintendo pads the right face button confirms; both can be changed in Settings > Accessories. A pad that SDL has no button layout for appears there with **Set Up Buttons**, which asks for each control and saves the layout to `~/.config/consoleplus/gamecontrollerdb.txt`. The package also installs the community [SDL_GameControllerDB](https://github.com/mdqinc/SDL_GameControllerDB) layouts (zlib licence) to `/usr/share/consoleplus/gamecontrollerdb.txt`.
- **Reconnect.** Console+ automatically reconnects the paired Bluetooth gamepad whenever the launcher opens. Tap the Guide-style button once to wake it. Set the paired device address in `~/.config/consoleplus/controller-address` (one Bluetooth address on its own line). The helper powers on the adapter if needed and retries until Linux exposes the gamepad. Keyboard and mouse navigation stay available. Starting a game with Enter or a click stops retries for that game session, including while the in-game overlay is open. Returning Home starts a fresh check. During gameplay, tap **PS** (or press **Super+P**) to open or dismiss the transparent Control Center overlay over the running game, hold **PS** to return to the Home screen while keeping the game running, or choose **Resume Game** / **Close Game**. The same helper can run directly as `integration/controller/reconnect.py`. Use the Settings controller diagnostics to check the buttons, including PS. SDL reads the buttons on Home and overlays, while a passive read-only `evdev` filter listens for the PS button during gameplay. Console+ uses the kernel controller charge percentage when available and falls back to SDL battery bands. Wired controllers may expose no charge reading. Use standard session input permissions.
- **Accessibility.** Settings > Accessibility has text size (up to 150%), high contrast, and motion and effects (automatic follows the system's reduced-motion preference).
- **Lightweight mode** (Settings > Modes) is for older computers: no effects or background blur, music that loads only when it plays, slower status checks, and, from the next start, drawing without GPU compositing (`WEBKIT_DISABLE_COMPOSITING_MODE`). Console+ suggests it once on computers with 8 GB of memory or less or only integrated graphics.
- **Control Center.** `wpctl` from WirePlumber controls the default PipeWire sink. NetworkManager and UPower provide Wi-Fi and battery status. MPRIS reports playback and controls the active media player. Power actions use the desktop session's systemd permissions.
  - **Sheets:** Display (brightness, night light through hyprsunset, and external monitors over DDC/CI with `ddcutil`, which needs the `i2c` group), Network (Wi-Fi on or off, disconnect, Bluetooth power and connected devices), Battery (time left and power profiles), Sound (output device and the equaliser) and Performance.
  - **Customise:** press **Options** in the Control Center to show, hide and reorder dock items and cards. Home and Power stay at either end. A Performance card is available.
- **Equaliser.** Ten bands with Flat, Bass Boost, Vocal and Treble presets, kept per output device. Console+ runs PipeWire's filter-chain as the user unit `consoleplus-equalizer.service`: a virtual sink that becomes the default output and plays into the chosen device. It writes no PipeWire or WirePlumber configuration; turning it off hands the default back. If EasyEffects runs too, both apply.
- **Performance overlay.** MangoHud (if installed) over games, with Off, Frame Rate, Compact and Detailed presets for all games or one game. Console+ loads it when a game starts (`MANGOHUD_CONFIGFILE` in its runtime directory, or gamescope's `--mangoapp`) and changes it live during play. The Performance sheet shows CPU, memory, GPU and the running game's own share; the NVIDIA GPU of a hybrid laptop is only asked while it is already awake.
- **Desktop mode** (Console+ session only: Power > Desktop Mode, or Settings > Modes) switches to your own Hyprland setup without signing out. Console+ reloads Hyprland with `~/.config/hypr/hyprland.lua` on top of the session config, holds back the config's startup commands, and starts the ones you keep on under `consoleplus-desktop.slice` (Settings > Modes lists them after the first use; ones the session already runs, and Console+ itself, start off). **Return to Console Mode** stops them all and reloads the session config. Nothing in `~/.config/hypr` is written. It needs the session files from this version (`session.lua`).

## Media

- **Apps.** The Media tab has Spotify, YouTube and Netflix, plus Jellyfin Media Player, Plex HTPC or Plex and Kodi when one of them is installed (native or Flatpak).
  - YouTube opens its TV interface (`youtube.com/tv`) full screen in a Chromium-family browser, with a profile of its own and a TV user agent, so it works with the D-pad. Netflix needs protected video (Widevine): it uses Chromium when the browser has Widevine, and otherwise Firefox in kiosk mode.
  - To add apps or replace a built-in one, create `~/.config/consoleplus/media-apps.json`. Entries with the same `id` replace the built-in app. Add `"windowClass"` to allow remote mode in it, and `"remoteKeys": false` for apps that read controllers themselves (Kodi and Plex HTPC do).

```json
[
  { "id": "freetube", "name": "FreeTube", "launchCmd": "freetube", "windowClass": "FreeTube" },
  { "id": "youtube", "name": "YouTube", "launchCmd": "chromium --app=https://www.youtube.com/" }
]
```

- **Remote mode** (Settings > Media and Phone Remote, on by default). While Console+ is hidden and a media app or a video has focus, the controller works like a TV remote:
  - the D-pad and left stick move (held directions repeat), Cross selects, Circle goes back, Square plays and pauses, Triangle toggles full screen, L1 and R1 skip, Options opens the menu;
  - in mpv Circle quits and L1/R1 move through the playlist, and in VLC Circle quits too;
  - the PS button brings Console+ back.
  It types keys with `wtype`, so it needs a Wayland compositor with the virtual keyboard protocol (Hyprland has it). It doesn't move a pointer.
- **Videos and Music.** The **Videos** and **Music** tiles open the Media Library: `~/Videos` and `~/Music` (your XDG folders), and `Videos`, `Movies` and `Music` folders on mounted drives, up to 5000 files each.
  - Videos play full screen in mpv, or VLC when mpv isn't installed, and remote mode works in both.
  - Music plays inside Console+, with tags and cover art read by [lofty](https://crates.io/crates/lofty). It shows in Now Playing and in the Control Center, and the Media tab's controls act on it while it plays. Starting a media app or a video pauses it.
- **Now Playing.** The card shows the position, can skip 10 seconds back or forward when the player allows it, and **Controls** chooses which MPRIS player the controls follow (Automatic picks the one playing).
- **Phone remote** (Settings > Media and Phone Remote, off by default). Console+ serves a remote page at `http://<this computer>:8787/` on your local network: a D-pad, the face buttons, PS (hold for Home), Options and Create, L1 and R1, media keys, volume and a text box that types into whatever has focus.
  - **Pairing.** Turn it on, scan the QR code (or type the address), choose **Pair a Phone** and enter the six-digit PIN on the phone. A PIN works for five minutes and five tries. Each phone gets its own token, kept as a SHA-256 hash in `~/.config/consoleplus/remote.json`; removing a phone in Settings disconnects it.
  - **Who can connect.** Only addresses on the local network (private, link-local and loopback), only by IP address or `localhost` (so a web page can't reach it through DNS rebinding), and WebSockets only from the remote page itself. Phones are limited to 60 messages a second, and text and keys aren't typed while the session is locked.
  - The connection is plain HTTP, like most TV remotes: use it on a network you trust. A firewall must allow TCP port 8787 from the local network.

## Themes and plugins

Settings > Themes and Plugins changes how Console+ looks and adds widgets.

- **Themes** set colours, corners and fonts, add a stylesheet, replace sounds and the Home
  music, set wallpapers (images or looping video) and the startup colours, and can replace the
  Home, Media or Apps screen with their own page.
- **Plugins** add widgets to Home, the Control Center and the Media tab.
- **Browse the Marketplace** lists what the catalogs offer (this repository's
  [`marketplace/index.json`](marketplace/index.json) by default; add others under Catalogs).
  Downloads are checked against the catalog's SHA-256 before they're installed. **Install from
  a File…** takes a zip.
- Theme screens and plugin widgets are web pages that run sandboxed: no access to your files,
  to Console+ or to the network, except the hosts a plugin lists, which you see before turning it
  on. They can only ask Console+ for a few things (open a game, an app or a menu, play a sound).
- If a theme's screen doesn't start, the built-in one is shown. Hold **PS and Options for 3
  seconds** to go back to the built-in theme at any time.
- Themes and plugins are kept in `~/.local/share/consoleplus/themes` and `plugins`.

On Home, the background and the Play button's glow take their colour from the selected game's
art.

To make one, see [docs/THEMES.md](docs/THEMES.md), [docs/PLUGINS.md](docs/PLUGINS.md) and
[marketplace/README.md](marketplace/README.md). The examples are in
[`marketplace/packages`](marketplace/packages).

## Troubleshooting and verification

- If a launch fails, check the existing UI toast. Game output goes to the user journal. Use `journalctl --user -u 'consoleplus-game-*' -n 100` for recent output. Run Console+ from a terminal to see startup errors.
- For a blank status field, check `wpctl status`, `nmcli device`, `upower -e`, or `playerctl -l` as appropriate. `udisksctl monitor` can help distinguish an unmounted drive from a scanner issue.
- If the keybind opens a second window or fails to focus Console+, check the launcher command and the `class` field in `hyprctl -j clients`. The app uses the session D-Bus for single-instance toggling.
- Run `cargo test --locked --manifest-path src-tauri/Cargo.toml` for the Lutris parser, drive scanner, and playtime tests. Run `npm run check` for frontend type checking.
- While a game runs, Console+ hides the WebView, suspends Svelte animations and audio, and pauses status polling, mount scans, and controller processing. The session monitor waits for systemd. Measure release startup to the first mapped frame separately from time to Home. The wake screen waits for input, then the selected profile transitions into Home. For memory, sum PSS for Console+ and its WebKit subprocesses so shared pages are counted proportionally.

### Measurements on the Arch test machine

With stock rendering, a fresh release process mapped a fullscreen Wayland window in 0.18–0.30 seconds. Console+ and its WebKit processes used 320–351 MiB combined PSS on the idle profile screen. The DMA-BUF override rendered correctly and used 306–325 MiB. NVIDIA PRIME offload also rendered correctly. The 150 MB idle target remains unmet.

During a seven-second sample with a test process running, the hidden launcher and its WebKit children used 0.0% sampled CPU. None of those processes appeared in NVIDIA's per-process GPU sample.
