# Making a Console+ plugin

A plugin adds **widgets**: small cards on Home (after the activity cards), in the Control Center
(after its cards) and on the Media tab (above Now Playing). People turn each plugin on in
Settings > Themes and Plugins, after seeing what it can reach. Home and Media widgets show on the
built-in screens: a theme that replaces Home or Media shows its own page instead.

The example plugin, [`marketplace/packages/clock-widget`](../marketplace/packages/clock-widget),
is a clock. Copy it to start.

## plugin.json

```json
{
  "consoleplusApi": 1,
  "id": "weather",
  "name": "Weather",
  "version": "1.0.0",
  "author": "You",
  "description": "Today's weather where you are.",
  "widgets": [
    { "slot": "home", "entry": "weather.html", "title": "Weather" },
    { "slot": "control-center", "entry": "weather.html", "title": "Weather" }
  ],
  "permissions": { "network": ["api.open-meteo.com"] }
}
```

| Field | Rules |
| --- | --- |
| `consoleplusApi`, `id`, `name`, `version`, `author`, `description` | As for themes ([THEMES.md](THEMES.md#themejson)). |
| `widgets` | One to three. `slot` is `home`, `control-center` or `media`; `entry` is an html file; `title` is at most 30 characters. |
| `permissions.network` | Up to 8 host names the widgets may reach over https (and load images from). Lowercase names with a dot; no addresses, `localhost` or `.local`. Leave it empty if you don't need the network. |

Files follow the same rules and limits as themes.

## Sizes

| Slot | Size |
| --- | --- |
| `home` | 420 × 236 |
| `control-center` | 272 × 348 |
| `media` | the column's width × 132 |

Your page's background should be transparent; Console+ draws the card, its border and the focus
ring, and shows the widget's title in the bottom-left corner.

## The sandbox

A widget runs in a sandboxed frame. It can't reach Console+, your files, other widgets or any
host you didn't list; there's no storage, no pop-ups, forms or nested frames; and scripts must
be files. It can make two calls through the bridge (load `consoleplus-bridge.js` from
[`marketplace/sdk`](../marketplace/sdk) first):

```js
ConsolePlus.on("init", (message) => {
  // message.slot says where you are; message.clock is the time as Console+ shows it.
  ConsolePlus.ready();   // within 3 seconds, or the card says the widget didn't start
});
ConsolePlus.on("clock", (message) => updateTime(message.clock));
ConsolePlus.on("input", (message) => {
  if (message.button === "cross") nextPage();   // your widget was selected
});
ConsolePlus.playSound("select");                // "move", "select" or "back"
```

Widgets can't launch games, open menus or take the controller: people move past them like any
other card.

## Testing and publishing

Check with `node marketplace/tools/validate.mjs path/to/plugin`, install it from a zip in
Settings > Themes and Plugins > Install from a File…, then turn it on under Plugins. To publish,
see [`marketplace/README.md`](../marketplace/README.md).
