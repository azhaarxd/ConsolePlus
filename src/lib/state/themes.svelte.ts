// Installed themes and plugins, and the active theme applied to the app: its design tokens,
// fonts and stylesheet (sanitised by themes.rs), sounds, wallpapers and startup colours. Theme
// screens and plugin widgets are sandboxed frames (ThemeScreen, PluginWidget).
//
// Safety: a screen that doesn't say it's ready within 3 seconds is replaced by the built-in
// one, and holding PS and Options for 3 seconds goes back to the built-in theme.
import * as api from "../api";
import type { RGB, WakePalette } from "../graphics/wakePalettes";
import { controllerState } from "../input.svelte";
import { setThemeSounds } from "../sound";
import { deck } from "./deck.svelte";

export type ThemeScreenName = "home" | "media" | "apps";
const SCREEN_NAMES: Record<ThemeScreenName, string> = { home: "Home", media: "Media", apps: "Apps" };
/** Token values the backend already checked; checked again for the preview's examples. */
const SAFE_TOKEN = /^[#a-zA-Z0-9 .,%()+\-/"]{1,120}$/;

function rgb(hex: string): RGB {
  const value = parseInt(hex.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}

class ThemeState {
  packages = $state<api.Packages>({ themes: [], plugins: [], broken: [] });
  loaded = $state(false);
  /** Screens that didn't start this session (`<theme>:<screen>`): the built-in ones show. */
  failed = $state<Record<string, true>>({});

  active = $derived(this.packages.themes.find((theme) => theme.id === deck.settings.theme) ?? null);
  base = $derived(this.active ? api.packageBase("theme", this.active.id) : "");

  /** The startup background's colours, when the theme sets them. */
  backdrop = $derived.by<WakePalette | null>(() => {
    const colours = this.active?.backdrop;
    if (!colours) return null;
    return {
      ribbons: [rgb(colours.ribbons[0]), rgb(colours.ribbons[1])],
      highlight: rgb(colours.highlight),
      moteCore: rgb(colours.highlight),
      moteHalo: rgb(colours.ribbons[0]),
      base: colours.base,
      particleFilter: "none",
    };
  });

  /** Home music from the theme. */
  ambient = $derived(this.active?.sounds.ambient ? this.base + this.active.sounds.ambient : null);

  private styleElement: HTMLStyleElement | null = null;
  private appliedKey: string | null = null;

  async load(): Promise<void> {
    try {
      this.packages = await api.packages();
    } catch (error) {
      console.error("Console+: reading themes and plugins", error);
    } finally {
      this.loaded = true;
    }
  }

  /** The page that replaces a screen, unless it failed this session. */
  screenUrl(screen: ThemeScreenName): string | null {
    const theme = this.active;
    const path = theme?.screens[screen];
    if (!theme || !path || this.failed[`${theme.id}:${screen}`]) return null;
    return this.base + path;
  }

  wallpaper(screen: ThemeScreenName): { url: string; video: boolean } | null {
    const path = this.active?.wallpapers[screen];
    if (!path) return null;
    return { url: this.base + path, video: /\.(webm|mp4)$/i.test(path) };
  }

  /** Widgets of plugins that are turned on, for one place. */
  widgets(slot: api.PluginWidget["slot"]): { key: string; plugin: api.PluginManifest; widget: api.PluginWidget; url: string }[] {
    const enabled = new Set(deck.settings.plugins ?? []);
    return this.packages.plugins
      .filter((plugin) => enabled.has(plugin.id))
      .flatMap((plugin) =>
        plugin.widgets
          .filter((widget) => widget.slot === slot)
          .map((widget) => ({
            key: `${plugin.id}:${widget.entry}`,
            plugin,
            widget,
            url: api.packageBase("plugin", plugin.id) + widget.entry,
          }))
      );
  }

  screenFailed(screen: ThemeScreenName, reason: string): void {
    const theme = this.active;
    if (!theme || this.failed[`${theme.id}:${screen}`]) return;
    this.failed = { ...this.failed, [`${theme.id}:${screen}`]: true };
    deck.pushToast({
      title: `${theme.name}'s ${SCREEN_NAMES[screen]} screen ${reason}`,
      subtitle: "Showing the built-in one. Hold PS and Options for 3 seconds to stop using the theme.",
      kind: "info",
    });
  }

  /** Puts the theme's look on the app, or takes it off. */
  async apply(theme: api.ThemeManifest | null): Promise<void> {
    const key = theme ? `${theme.id}@${theme.version}` : null;
    if (key === this.appliedKey) return;
    this.appliedKey = key;
    if (!this.styleElement) {
      this.styleElement = document.createElement("style");
      this.styleElement.id = "consoleplus-theme";
      document.head.append(this.styleElement);
    }
    this.styleElement.textContent = "";
    setThemeSounds({});
    if (!theme) return;

    // Tokens beat the accent colour chosen in Settings (an inline style), and give way to high
    // contrast, which has to win.
    const tokens = Object.entries(theme.tokens ?? {})
      .filter(([name, value]) => /^--[a-z0-9-]+$/.test(name) && SAFE_TOKEN.test(value) && !/url|image/i.test(value))
      .map(([name, value]) => `  ${name}: ${value} !important;`)
      .join("\n");
    let css = "";
    try {
      css = await api.theme_style(theme.id);
    } catch (error) {
      deck.pushToast({
        title: `${theme.name}'s stylesheet wasn't used`,
        subtitle: error instanceof Error ? error.message : String(error),
        kind: "info",
      });
    }
    if (this.appliedKey !== key) return;
    this.styleElement.textContent = `:root:not([data-contrast="high"]) {\n${tokens}\n}\n${css}`;
    const base = api.packageBase("theme", theme.id);
    setThemeSounds(Object.fromEntries(Object.entries(theme.sounds ?? {}).map(([name, path]) => [name, base + path])));
  }

  async useTheme(id: string | null): Promise<boolean> {
    if (id) this.failed = Object.fromEntries(Object.entries(this.failed).filter(([key]) => !key.startsWith(`${id}:`)));
    return deck.updateSettings({ theme: id });
  }

  async setPlugin(id: string, on: boolean): Promise<boolean> {
    const current = deck.settings.plugins ?? [];
    const plugins = on ? [...new Set([...current, id])] : current.filter((known) => known !== id);
    return deck.updateSettings({ plugins });
  }

  /** Holding PS and Options for 3 seconds goes back to the built-in theme. */
  watchResetChord(): () => void {
    let since = 0;
    const timer = setInterval(() => {
      const held = controllerState.pressedButtons.ps && controllerState.pressedButtons.options;
      if (!held) {
        since = 0;
        return;
      }
      since ||= performance.now();
      if (performance.now() - since >= 3000 && deck.settings.theme) {
        since = performance.now() + 60_000;
        void this.useTheme(null).then(() =>
          deck.pushToast({ title: "Back to the built-in theme", subtitle: "Choose a theme again in Settings > Themes and Plugins.", kind: "info" })
        );
      }
    }, 200);
    return () => clearInterval(timer);
  }
}

export const themes = new ThemeState();
