# Making a Console+ theme

A theme changes how Console+ looks and sounds. It can:

- set **design tokens** (colours, corner radii, the UI font);
- add **fonts** and a **stylesheet**;
- replace **sounds** and the Home music;
- set **wallpapers** for Home, Media and Apps (images or muted looping video);
- set the **startup screen's colours**;
- replace the **Home, Media or Apps screen** with its own page.

The example theme, [`marketplace/packages/aurora`](../marketplace/packages/aurora), uses every one
of these. Copy it to start.

## Layout

```
my-theme/
  theme.json            the manifest (required)
  theme.css             a stylesheet (optional)
  consoleplus-bridge.js a copy of marketplace/sdk/consoleplus-bridge.js (only for screens)
  home.html, home.js    a screen (optional)
  fonts/, sounds/, ...  anything the manifest names
```

File names may only use letters, digits, `.`, `_` and `-`, and must not start with a dot. Only
these file types are allowed: json, html, js, mjs, css, png, jpg, jpeg, webp, gif, svg, woff,
woff2, ttf, otf, wav, ogg, mp3, webm, mp4, txt and md. A package is at most 20 MB zipped,
64 MB unpacked, 400 files and 16 MB a file.

## theme.json

```json
{
  "consoleplusApi": 1,
  "id": "my-theme",
  "name": "My Theme",
  "version": "1.0.0",
  "author": "You",
  "description": "What it looks like, in a sentence or two.",
  "tokens": { "--accent": "#2fbf8f", "--accent-rgb": "47 191 143", "--radius-md": "16px" },
  "fonts": [{ "family": "My Sans", "src": "fonts/my-sans.woff2", "weight": "100 900" }],
  "sounds": { "select": "sounds/select.wav", "ambient": "sounds/home.mp3" },
  "wallpapers": { "home": "wallpaper.webp", "media": "loop.webm" },
  "backdrop": {
    "ribbons": ["#2fbf8f", "#5b7cfa"],
    "highlight": "#c8fff0",
    "base": ["#0b2a2a", "#0a1d2b", "#08121f", "#050910"]
  },
  "css": "theme.css",
  "screens": { "home": "home.html" }
}
```

| Field | Rules |
| --- | --- |
| `consoleplusApi` | `1`. |
| `id` | 2 to 48 lowercase letters, digits and dashes. Never change it: updates are matched by id. |
| `version` | `major.minor.patch`. Raise it for every release. |
| `name`, `author`, `description` | At most 40, 60 and 300 characters. |
| `tokens` | Only the tokens below. Values may use letters, digits, spaces and `# . , % ( ) - + / "`, up to 120 characters, with no `url`, `image` or `expression`. |
| `fonts` | Up to 8. `family` is letters, digits, spaces, `-` and `_`. `weight` is `normal`, `bold` or numbers such as `400` or `100 900`. `style` is `normal` or `italic`. |
| `sounds` | `nav`, `select`, `back`, `tab`, `ccOpen`, `ccClose`, `notify`, `launch`, `boot`, and `ambient` (the Home music). wav, ogg or mp3. |
| `wallpapers` | `home`, `media`, `apps`. An image, or webm or mp4 video, which plays muted and loops. On Home it shows where there's no game art. |
| `backdrop` | The startup screen: two ribbon colours, a highlight and four base colours, all `#rrggbb`. |
| `css` | A stylesheet (see below). |
| `screens` | `home`, `media`, `apps`: a page that replaces that screen (see below). |

Tokens a theme can set: `--accent`, `--accent-rgb`, `--bg-card`, `--bg-card-hover`, `--bg-deep`,
`--bg-elevated`, `--bg-pill-focus`, `--bg-pill-rest`, `--bg-sheet`, `--bg-smoke`,
`--border-bright`, `--border-subtle`, `--fg`, `--fg-rgb`, `--focus-ring-color`,
`--focus-ring-width`, `--font-ui`, `--ps-amber`, `--ps-blue`, `--ps-blue-deep`, `--ps-cyan`,
`--ps-danger`, `--ps-online`, `--ps-void`, `--radius-lg`, `--radius-md`, `--radius-pill`,
`--radius-sm`, `--shade-rgb`, `--system-wall`, `--text-muted`, `--text-primary`,
`--text-secondary`. The `-rgb` tokens are three numbers, such as `47 191 143`. Their defaults are
in [`src/app.css`](../src/app.css). While your theme is in use, its tokens replace the accent
colour chosen in Settings > Sound and Screen. With high contrast turned on (Settings >
Accessibility), tokens are ignored so text stays readable.

Console+ also sets `--game-accent`, a colour taken from the selected game's art. Your stylesheet
can use it.

## The stylesheet

The stylesheet is added after Console+'s own, so it can restyle anything; class names can change
between versions, so prefer tokens where they're enough. It's checked before it's used:

- `url()` may only name the theme's own images and fonts, by relative path;
- `@import`, `@namespace`, backslash escapes, `expression(`, `javascript:`, `behavior`,
  `-moz-binding`, `image-set(`, `src(` and `</` aren't allowed;
- at most 256 KB.

If it breaks a rule, the theme's tokens, sounds and wallpapers are still used and you'll see why
the stylesheet wasn't.

## Screens

A screen is a web page that replaces Home, Media or Apps. It runs in a sandboxed frame:

- it has no access to Console+, your files or the network (no `fetch`, no external images);
- scripts, styles, fonts and media load only from the theme itself; game art from your library
  and `data:` images also load;
- scripts must be files (no inline `<script>`); inline styles are fine;
- there's no storage (`localStorage` throws), no pop-ups, forms or nested frames.

It talks to Console+ only through the bridge. Load `consoleplus-bridge.js` (copy it from
[`marketplace/sdk`](../marketplace/sdk)) before your own script:

```html
<script src="consoleplus-bridge.js"></script>
<script src="home.js" defer></script>
```

```js
ConsolePlus.on("init", (message) => {
  render(message.data);   // games, apps, clock, profile name, now playing
  ConsolePlus.ready();    // within 3 seconds, or the built-in screen comes back
});
ConsolePlus.on("update", (message) => render(message.data));
ConsolePlus.on("focus", (message) => showFocus(message.focused));
ConsolePlus.on("input", (message) => {
  if (message.button === "up") ConsolePlus.leave();          // back to the top bar
  if (message.button === "cross") ConsolePlus.launchGame(id);
});
```

Types for all of this are in [`consoleplus-bridge.d.ts`](../marketplace/sdk/consoleplus-bridge.d.ts).

**Messages you get**

| Event | When | Contents |
| --- | --- | --- |
| `init` | The page has loaded. | `screen` and `data`. |
| `update` | The library, clock or now-playing changed. | `data`. |
| `focus` | Your screen gained or lost the controller. | `focused`. |
| `input` | A button, while you have focus. | `button`: `cross`, `circle`, `square`, `triangle`, `up`, `down`, `left`, `right`, `l2`, `r2`, `options` or `share`. |

`data` has `games` (most recently played first, with `id`, `title`, art addresses, `playtimeMinutes`,
`lastPlayed` and `source`), `focusedGameId`, `apps` (desktop apps on Apps, media apps elsewhere),
`clock`, `profileName` and `nowPlaying`.

**Calls you can make**

| Call | Does |
| --- | --- |
| `ready()` | Says the screen started. |
| `launchGame(id)` | Starts a game from the library. |
| `launchApp(id)` | Opens one of the apps you were given. |
| `openOverlay(name)` | Opens `control-center`, `search`, `settings`, `game-library` or `trophies`. |
| `playSound(name)` | Plays `move`, `select` or `back`. |
| `setFocusedGame(id)` | Makes Console+ treat a game as selected (its music and background colours). |
| `leave()` | Gives the controller back to Console+ (focus goes to the top bar). |

Anything else is ignored, as are more than 30 calls a second.

**Rules that keep people from getting stuck.** PS (Control Center) and L1/R1 (switching tabs)
always go to Console+. Moving Up from your top row, or pressing Circle, should call `leave()`.
If your page doesn't call `ready()` within 3 seconds, Console+ shows its built-in screen for the
rest of the session. And holding **PS and Options for 3 seconds** always goes back to the built-in
theme.

## Testing

1. Check it: `node marketplace/tools/validate.mjs path/to/my-theme`.
2. Install it: zip the folder (the manifest at the top, or inside one folder), then in Console+
   go to Settings > Themes and Plugins > Install from a File… and enter the zip's path. Or copy
   the folder to `~/.local/share/consoleplus/themes/<id>/` and reopen the page.
3. Choose it under Theme.

In the browser preview (`npm run dev`), packages in `marketplace/packages` show up in the
marketplace and can be "installed" without a zip.

## Publishing

See [`marketplace/README.md`](../marketplace/README.md).
