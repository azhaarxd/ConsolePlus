# GTA III, Vice City and San Andreas under Console+

These three games (installed on MyDrive under `GTA - The Original Trilogy`) are launched with
`umu-run` (GE-Proton) in the prefix `~/Games/gta-trilogy-pfx`. Setup that makes them start straight
to the game, on black, with no white window:

1. **Wine virtual desktop** in the prefix (`user.reg`):
   - `[Software\\Wine\\Explorer]` `"Desktop"="Default"` and
     `[Software\\Wine\\Explorer\\Desktops]` `"Default"="1920x1200"`.
   - The games then always open inside one normal, managed window (class `explorer.exe`, title
     `Wine Desktop`). Console+ finds that window, and the games run even when they don't have
     focus.
   - `[Control Panel\\Colors]` `"Background"="0 0 0"` makes that desktop black, not Wine blue.
2. **Hyprland rule** in `~/.config/hypr/custom/rules.lua` makes the `Wine Desktop` window
   fullscreen and opaque.
3. **Intro movies:**
   - The games wait on their intro movies, and if a movie can't play they sit on a black or white
     screen until a key is pressed. So DirectShow must stay enabled: don't add
     `quartz,amstream,mciqtz32=d` to `WINEDLLOVERRIDES`.
   - `movies/Logo.mpg` and `movies/GTAtitles.mpg` are replaced with a 0.1 s black clip, so the
     intros finish instantly. The originals are kept next to them as `*.mpg.playdeck-original`
     (named before the launcher became Console+); rename them back to get the intros again.
4. **`ConsolePlusBlackWindow.asi`** (source in this folder) is copied to `GTA3/scripts` and
   `GTAVC/scripts`. III and Vice City register their window with no background, which Wine shows
   as white until the first frame. The plugin gives the window a black background. San Andreas
   doesn't need it. Copies installed before the rename are named `PlayDeckBlackWindow.asi`; they
   are the same plugin and keep working, since the ASI loader loads any `.asi` file in `scripts`.
5. **Renderer and speed:**
   - DXVK, not WineD3D (no `PROTON_USE_WINED3D`). It is faster to the menu and has no white
     first frame.
   - `PROTON_USE_XALIA=0` and `PROTONFIXES_DISABLE=1` skip Proton start-up work these games don't
     need.

Each game reaches its main menu about 10 to 20 s after launch (less when the drive's files are
already cached).
