// Sampled PlayStation 5 System Audio Engine + Dual-Deck Game Hub BGM Crossfader.
// Uses genuine PS5 UI audio samples via WebAudio AudioBuffers (0ms latency) with
// procedural WebAudio synthesis fallback + smooth dual-channel HTMLAudioElement BGM mixing.

import { HOME_INTRO_SWEEP_AT_SECONDS } from "./homeIntroTiming";

type SfxKey =
  | "nav"
  | "select"
  | "back"
  | "tab"
  | "ccOpen"
  | "ccClose"
  | "notify"
  | "launch"
  | "boot";

const SFX_PATHS: Record<SfxKey, string> = {
  nav: "/sfx/default/nav.wav",
  select: "/sfx/default/select.wav",
  back: "/sfx/default/back.wav",
  tab: "/sfx/default/tab.wav",
  ccOpen: "/sfx/default/cc-open.wav",
  ccClose: "/sfx/default/cc-close.wav",
  notify: "/sfx/default/notify.mp3",
  launch: "/sfx/default/launch.wav",
  boot: "/sfx/default/boot.mp3",
};

export const HOME_AMBIENT_URL = "/sfx/default/home-ambient.mp3";

/** Sounds the active theme replaces (themes.svelte.ts), by name. */
let themeSfx: Partial<Record<SfxKey, string>> = {};
const sfxPath = (key: SfxKey) => themeSfx[key] ?? SFX_PATHS[key];

let ctx: AudioContext | null = null;
let masterGain: GainNode | null = null;
let volumePercent = 75;
let homeMusicEnabled = true;
let suspendedForGame = false;
let preloadStarted = false;

const buffers = new Map<SfxKey, AudioBuffer>();

function ensureContext(): AudioContext | null {
  if (suspendedForGame || typeof window === "undefined") return null;
  if (!ctx) {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext })
        .webkitAudioContext;
    if (!AudioCtx) return null;
    ctx = new AudioCtx();
    masterGain = ctx.createGain();
    masterGain.gain.value = (volumePercent / 100) * 0.68;
    masterGain.connect(ctx.destination);
  }
  if (ctx.state === "suspended") {
    ctx.resume().catch(() => {});
  }
  if (!preloadStarted) {
    preloadStarted = true;
    void preloadSfxBuffers(ctx);
  }
  return ctx;
}

async function preloadSfxBuffers(audio: AudioContext): Promise<void> {
  const entries = Object.entries(SFX_PATHS) as Array<[SfxKey, string]>;
  await Promise.allSettled(
    entries.map(async ([key, path]) => {
      const res = await fetch(themeSfx[key] ?? path);
      if (!res.ok) return;
      const arr = await res.arrayBuffer();
      const decoded = await audio.decodeAudioData(arr);
      buffers.set(key, decoded);
    })
  );
}

function playBuffer(
  key: SfxKey,
  gainAmount = 1,
  playbackRate = 1,
  delaySec = 0
): boolean {
  const audio = ensureContext();
  const buf = buffers.get(key);
  if (!audio || !masterGain || !buf) return false;

  const src = audio.createBufferSource();
  const g = audio.createGain();
  src.buffer = buf;
  src.playbackRate.value = playbackRate;
  g.gain.value = gainAmount;

  src.connect(g);
  g.connect(masterGain);
  src.start(audio.currentTime + delaySec);
  return true;
}

// ---------------------------------------------------------------------------
// Dual-Deck PS5 Home Ambient & Per-Game Orchestral Theme Music Crossfader
// ---------------------------------------------------------------------------

type BgmDeck = {
  el: HTMLAudioElement;
  url: string;
  currentVol: number;
  targetVol: number;
  baseScale: number;
};

let bgmDecks: [BgmDeck, BgmDeck] | null = null;
let activeDeckIdx: 0 | 1 = 0;
let currentTargetUrl: string | null = null;
let bgmDucked = false;
let bgmForceSilence = false;
let fadeTimer: ReturnType<typeof setInterval> | null = null;
let lightweightAudio = false;

function ensureBgmDecks(): [BgmDeck, BgmDeck] | null {
  if (typeof window === "undefined" || typeof Audio === "undefined") return null;
  if (!bgmDecks) {
    const make = (): BgmDeck => {
      const el = new Audio();
      el.loop = true;
      el.preload = lightweightAudio ? "none" : "auto";
      el.volume = 0;
      return { el, url: "", currentVol: 0, targetVol: 0, baseScale: 0.34 };
    };
    bgmDecks = [make(), make()];
  }
  return bgmDecks;
}

function computeEffectiveTarget(baseScale: number): number {
  if (
    suspendedForGame ||
    !homeMusicEnabled ||
    bgmForceSilence ||
    volumePercent <= 0
  ) {
    return 0;
  }
  const master = volumePercent / 100;
  const duck = bgmDucked ? 0.34 : 1;
  return Math.min(1, Math.max(0, baseScale * master * duck));
}

function refreshDeckTargets(): void {
  const decks = ensureBgmDecks();
  if (!decks) return;

  for (let i = 0; i < 2; i++) {
    const d = decks[i];
    if (i === activeDeckIdx && currentTargetUrl && d.url === currentTargetUrl) {
      d.targetVol = computeEffectiveTarget(d.baseScale);
      if (d.targetVol > 0.002 && d.el.paused && !suspendedForGame) {
        d.el.play().catch(() => {});
      }
    } else {
      d.targetVol = 0;
    }
  }
  startFadeLoop();
}

function startFadeLoop(): void {
  if (fadeTimer !== null) return;
  fadeTimer = setInterval(() => {
    const decks = bgmDecks;
    if (!decks) {
      stopFadeLoop();
      return;
    }

    let stillMoving = false;
    for (const d of decks) {
      if (suspendedForGame) {
        d.currentVol = 0;
        d.targetVol = 0;
        d.el.volume = 0;
        if (!d.el.paused) d.el.pause();
        continue;
      }

      const diff = d.targetVol - d.currentVol;
      if (Math.abs(diff) <= 0.004) {
        d.currentVol = d.targetVol;
        d.el.volume = d.currentVol;
        if (d.currentVol <= 0.001 && !d.el.paused) {
          d.el.pause();
        }
      } else {
        stillMoving = true;
        // Smooth asymmetric fade: fast responsive fade-out (0.14), lush PS5 swell-in (0.075)
        const stepRate = diff > 0 ? 0.075 : 0.14;
        d.currentVol += diff * stepRate;
        d.el.volume = Math.min(1, Math.max(0, d.currentVol));
      }
    }

    if (!stillMoving) {
      stopFadeLoop();
    }
  }, 36);
}

function stopFadeLoop(): void {
  if (fadeTimer !== null) {
    clearInterval(fadeTimer);
    fadeTimer = null;
  }
}

export function setBgmTrack(
  url: string | null,
  options?: { isGameTheme?: boolean; ducked?: boolean; forceSilence?: boolean }
): void {
  if (options?.ducked !== undefined) bgmDucked = options.ducked;
  if (options?.forceSilence !== undefined) bgmForceSilence = options.forceSilence;

  const decks = ensureBgmDecks();
  if (!decks) return;

  const baseScale = options?.isGameTheme ? 0.48 : 0.28;

  if (url === currentTargetUrl) {
    decks[activeDeckIdx].baseScale = baseScale;
    refreshDeckTargets();
    return;
  }

  currentTargetUrl = url;
  if (!url) {
    refreshDeckTargets();
    return;
  }

  // Crossfade onto the inactive deck (unless the other deck already loaded this exact URL)
  const nextIdx: 0 | 1 = decks[activeDeckIdx].url === url ? activeDeckIdx : activeDeckIdx === 0 ? 1 : 0;
  activeDeckIdx = nextIdx;
  const nextDeck = decks[nextIdx];

  if (nextDeck.url !== url) {
    nextDeck.el.pause();
    nextDeck.url = url;
    nextDeck.el.src = url;
    nextDeck.el.currentTime = 0;
    nextDeck.currentVol = 0;
    nextDeck.el.volume = 0;
  }
  nextDeck.baseScale = baseScale;
  refreshDeckTargets();
}

/** Lightweight mode: music loads only when it starts playing. */
export function setLightweightAudio(on: boolean): void {
  lightweightAudio = on;
  for (const deck of bgmDecks ?? []) if (!deck.url) deck.el.preload = on ? "none" : "auto";
}

export function setHomeMusicEnabled(enabled: boolean): void {
  homeMusicEnabled = enabled;
  refreshDeckTargets();
}

export function setSoundVolume(percent: number): void {
  volumePercent = Math.max(0, Math.min(100, percent));
  if (masterGain && ctx) {
    masterGain.gain.setTargetAtTime(
      (volumePercent / 100) * 0.68,
      ctx.currentTime,
      0.02
    );
  }
  refreshDeckTargets();
}

export function getSoundVolume(): number {
  return volumePercent;
}

export function setAudioSuspended(suspended: boolean): void {
  suspendedForGame = suspended;
  if (suspended && bgmDecks) {
    stopFadeLoop();
    for (const d of bgmDecks) {
      d.currentVol = 0;
      d.el.volume = 0;
      if (!d.el.paused) d.el.pause();
    }
  } else if (!suspended) {
    refreshDeckTargets();
  }

  if (!ctx) return;
  if (suspended && ctx.state === "running") {
    ctx.suspend().catch(() => {});
  } else if (!suspended && ctx.state === "suspended") {
    ctx.resume().catch(() => {});
  }
}

export function unlockAudio(): void {
  ensureContext();
  // Also nudge active BGM element in case browser autoplay policy held it before first input
  if (bgmDecks && !suspendedForGame) {
    const active = bgmDecks[activeDeckIdx];
    if (active.url && active.targetVol > 0.002 && active.el.paused) {
      active.el.play().catch(() => {});
    }
  }
}

// ---------------------------------------------------------------------------
// Sampled PS5 System UI Cues (with procedural WebAudio fallback)
// ---------------------------------------------------------------------------

/** Genuine PS5 crossbar navigation tap */
export function playMove(vertical = false): void {
  if (volumePercent <= 0) return;
  if (playBuffer("nav", 0.72, vertical ? 0.94 : 1.0)) return;

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const body = audio.createOscillator();
  const bodyGain = audio.createGain();
  body.type = "sine";
  body.frequency.setValueAtTime(vertical ? 480 : 545, now);
  body.frequency.exponentialRampToValueAtTime(vertical ? 310 : 355, now + 0.044);

  bodyGain.gain.setValueAtTime(0.0001, now);
  bodyGain.gain.linearRampToValueAtTime(0.19, now + 0.0035);
  bodyGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.048);

  body.connect(bodyGain);
  bodyGain.connect(masterGain);
  body.start(now);
  body.stop(now + 0.052);
}

/** Genuine PS5 L1/R1 tab glide */
export function playTab(dir: -1 | 1 = 1): void {
  if (volumePercent <= 0) return;
  if (playBuffer("tab", 0.78, dir > 0 ? 1.04 : 0.94)) return;

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const osc = audio.createOscillator();
  const gain = audio.createGain();
  osc.type = "sine";
  osc.frequency.setValueAtTime(dir > 0 ? 440 : 587.33, now);
  osc.frequency.exponentialRampToValueAtTime(dir > 0 ? 659.25 : 440, now + 0.09);

  gain.gain.setValueAtTime(0.0001, now);
  gain.gain.linearRampToValueAtTime(0.18, now + 0.012);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.11);

  osc.connect(gain);
  gain.connect(masterGain);
  osc.start(now);
  osc.stop(now + 0.115);
}

/** Genuine PS5 activation / selection bell */
export function playSelect(): void {
  if (volumePercent <= 0) return;
  if (playBuffer("select", 0.76, 1.0)) return;

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const partials: Array<[number, number, number]> = [
    [659.25, 0.22, 0],
    [987.77, 0.14, 0.016],
    [1318.51, 0.055, 0.028],
  ];

  for (const [freq, amp, delay] of partials) {
    const osc = audio.createOscillator();
    const gain = audio.createGain();
    const t = now + delay;
    osc.type = "sine";
    osc.frequency.setValueAtTime(freq, t);
    gain.gain.setValueAtTime(0.0001, t);
    gain.gain.linearRampToValueAtTime(amp, t + 0.007);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.22);
    osc.connect(gain);
    gain.connect(masterGain);
    osc.start(t);
    osc.stop(t + 0.24);
  }
}

/** Genuine PS5 back / dismiss release */
export function playBack(): void {
  if (volumePercent <= 0) return;
  if (playBuffer("back", 0.78, 1.0)) return;

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const osc = audio.createOscillator();
  const gain = audio.createGain();
  osc.type = "sine";
  osc.frequency.setValueAtTime(493.88, now);
  osc.frequency.exponentialRampToValueAtTime(311.13, now + 0.14);

  gain.gain.setValueAtTime(0.0001, now);
  gain.gain.linearRampToValueAtTime(0.2, now + 0.008);
  gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.155);

  osc.connect(gain);
  gain.connect(masterGain);
  osc.start(now);
  osc.stop(now + 0.165);
}

/** Genuine PS5 Control Center summon / dismiss */
export function playControlCenter(opening = true): void {
  if (volumePercent <= 0) return;
  if (playBuffer(opening ? "ccOpen" : "ccClose", 0.82, 1.0)) return;

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const notes = opening ? [369.99, 554.37, 739.99] : [554.37, 369.99];
  notes.forEach((freq, i) => {
    const osc = audio.createOscillator();
    const gain = audio.createGain();
    const t = now + i * 0.028;
    osc.type = "sine";
    osc.frequency.setValueAtTime(freq, t);
    gain.gain.setValueAtTime(0.0001, t);
    gain.gain.linearRampToValueAtTime(0.15, t + 0.015);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.26);
    osc.connect(gain);
    gain.connect(masterGain!);
    osc.start(t);
    osc.stop(t + 0.28);
  });
}

/** Synchronized PS5 Profile Login -> Home Small-Ribbon-Sweep & Dock */
export function playLoginToHome(): void {
  if (volumePercent <= 0) return;
  playSelect();

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const bufferSize = Math.floor(audio.sampleRate * 1.65);
  const noiseBuffer = audio.createBuffer(1, bufferSize, audio.sampleRate);
  const data = noiseBuffer.getChannelData(0);
  for (let i = 0; i < bufferSize; i++) {
    data[i] = (Math.random() * 2 - 1) * 0.3;
  }
  const noise = audio.createBufferSource();
  noise.buffer = noiseBuffer;

  const filter = audio.createBiquadFilter();
  filter.type = "bandpass";
  filter.Q.value = 2.6;
  filter.frequency.setValueAtTime(200, now);
  filter.frequency.exponentialRampToValueAtTime(1350, now + 1.32);
  filter.frequency.exponentialRampToValueAtTime(380, now + 2.02);

  const sweepGain = audio.createGain();
  sweepGain.gain.setValueAtTime(0.0001, now);
  sweepGain.gain.linearRampToValueAtTime(0.1, now + 0.59);
  sweepGain.gain.exponentialRampToValueAtTime(0.0001, now + 2.04);

  noise.connect(filter);
  filter.connect(sweepGain);
  sweepGain.connect(masterGain);
  noise.start(now);
  noise.stop(now + 2.08);

  const dockAt = now + HOME_INTRO_SWEEP_AT_SECONDS;
  const dock = audio.createOscillator();
  const dockGain = audio.createGain();
  dock.type = "sine";
  dock.frequency.setValueAtTime(116.54, dockAt);
  dock.frequency.exponentialRampToValueAtTime(73.42, dockAt + 0.75);

  dockGain.gain.setValueAtTime(0.0001, dockAt);
  dockGain.gain.linearRampToValueAtTime(0.2, dockAt + 0.12);
  dockGain.gain.exponentialRampToValueAtTime(0.0001, dockAt + 0.88);

  dock.connect(dockGain);
  dockGain.connect(masterGain);
  dock.start(dockAt);
  dock.stop(dockAt + 0.92);
}

/** Genuine PS5 notification / trophy chime */
export function playNotify(): void {
  if (volumePercent <= 0) return;
  if (playBuffer("notify", 0.72, 1.0)) return;

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const arp = [659.25, 830.61, 987.77];
  arp.forEach((freq, i) => {
    const osc = audio.createOscillator();
    const gain = audio.createGain();
    const t = now + i * 0.068;
    osc.type = "sine";
    osc.frequency.setValueAtTime(freq, t);
    gain.gain.setValueAtTime(0.0001, t);
    gain.gain.linearRampToValueAtTime(0.18, t + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.36);
    osc.connect(gain);
    gain.connect(masterGain!);
    osc.start(t);
    osc.stop(t + 0.38);
  });
}

/** Genuine PS5 game launch cue + sub-bass cinema dive */
export function playLaunch(): void {
  if (volumePercent <= 0) return;
  playBuffer("launch", 0.85, 1.0);

  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  const sub = audio.createOscillator();
  const subGain = audio.createGain();
  sub.type = "sine";
  sub.frequency.setValueAtTime(82.41, now);
  sub.frequency.exponentialRampToValueAtTime(46.25, now + 1.85);
  subGain.gain.setValueAtTime(0.0001, now);
  subGain.gain.linearRampToValueAtTime(0.38, now + 0.16);
  subGain.gain.exponentialRampToValueAtTime(0.0001, now + 1.98);
  sub.connect(subGain);
  subGain.connect(masterGain);
  sub.start(now);
  sub.stop(now + 2.02);
}

/** Genuine PS5 cold-boot startup chime + Stage 2 blue-gold wave bloom */
export function playBootChime(): void {
  if (volumePercent <= 0) return;
  const audio = ensureContext();
  if (!audio || !masterGain) return;
  const now = audio.currentTime;

  // Trigger genuine recorded PS5 startup sample (either decoded buffer or HTMLAudioElement if still decoding)
  if (!playBuffer("boot", 0.85, 1.0, 0.32)) {
    const bootEl = new Audio(sfxPath("boot"));
    bootEl.volume = Math.min(1, (volumePercent / 100) * 0.65);
    setTimeout(() => {
      if (!suspendedForGame) bootEl.play().catch(() => {});
    }, 320);
  }

  // Stage 2 (3.40s - 9.20s): Evolving blue-gold bokeh wave shimmer & warm ambient pad
  const padVoices = [146.83, 220.0, 293.66, 369.99, 440.0, 554.37, 659.25];
  padVoices.forEach((freq, idx) => {
    const osc = audio.createOscillator();
    const filter = audio.createBiquadFilter();
    const gain = audio.createGain();
    const start = now + 3.4 + idx * 0.14;

    osc.type = idx < 4 ? "sine" : "triangle";
    osc.frequency.setValueAtTime(freq * 0.998, start);
    osc.frequency.linearRampToValueAtTime(freq, start + 1.35);

    filter.type = "lowpass";
    filter.frequency.setValueAtTime(260, start);
    filter.frequency.exponentialRampToValueAtTime(2400, start + 2.1);
    filter.frequency.exponentialRampToValueAtTime(560, start + 5.6);

    gain.gain.setValueAtTime(0.0001, start);
    gain.gain.linearRampToValueAtTime(idx < 2 ? 0.14 : 0.068, start + 1.45);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + 5.75);

    osc.connect(filter);
    filter.connect(gain);
    gain.connect(masterGain!);
    osc.start(start);
    osc.stop(start + 5.85);
  });
}

/** Uses a theme's sounds (name to URL; empty for the built-in ones) and loads them again. */
export function setThemeSounds(sounds: Record<string, string>): void {
  const next: Partial<Record<SfxKey, string>> = {};
  for (const key of Object.keys(SFX_PATHS) as SfxKey[]) {
    if (sounds[key]) next[key] = sounds[key];
  }
  if (JSON.stringify(next) === JSON.stringify(themeSfx)) return;
  themeSfx = next;
  buffers.clear();
  if (ctx) void preloadSfxBuffers(ctx);
}
