// Music from the local library, played inside Console+. While it has a track it is what the
// media controls, the Control Center and the Media tab show; otherwise they follow MPRIS.
import { music_url, type MediaFile } from "../api";
import type { NowPlaying } from "../types";

class LocalPlayer {
  queue = $state<MediaFile[]>([]);
  index = $state(0);
  playing = $state(false);
  positionMs = $state(0);
  durationMs = $state(0);
  error = $state("");
  private audio: HTMLAudioElement | null = null;
  private loadSequence = 0;

  readonly current = $derived(this.queue[this.index]);
  /** Shown as Now Playing while there is a track. */
  readonly track = $derived.by<NowPlaying>(() => {
    const file = this.current;
    if (!file) return null;
    return {
      title: file.title,
      artist: file.artist,
      art: file.art,
      playing: this.playing,
      player: "Console+",
      positionMs: this.positionMs,
      lengthMs: this.durationMs || file.durationMs,
      canSeek: true,
    };
  });

  private element(): HTMLAudioElement {
    if (this.audio) return this.audio;
    const audio = new Audio();
    audio.preload = "auto";
    audio.addEventListener("timeupdate", () => { this.positionMs = Math.round(audio.currentTime * 1000); });
    audio.addEventListener("durationchange", () => {
      this.durationMs = Number.isFinite(audio.duration) ? Math.round(audio.duration * 1000) : 0;
    });
    audio.addEventListener("play", () => { this.playing = true; });
    audio.addEventListener("pause", () => { this.playing = false; });
    audio.addEventListener("ended", () => { void this.next(true); });
    audio.addEventListener("error", () => {
      if (this.current) this.error = `Couldn't play ${this.current.title}.`;
      this.playing = false;
    });
    this.audio = audio;
    return audio;
  }

  /** Plays `queue` from `index`. */
  async play(queue: MediaFile[], index: number): Promise<void> {
    this.queue = queue;
    await this.load(index);
  }

  private async load(index: number): Promise<void> {
    const file = this.queue[index];
    if (!file) return this.stop();
    const sequence = ++this.loadSequence;
    this.index = index;
    this.positionMs = 0;
    this.durationMs = file.durationMs ?? 0;
    this.error = "";
    try {
      const url = await music_url(file.path);
      if (sequence !== this.loadSequence) return;
      const audio = this.element();
      // The preview's stand-in audio is a blob URL: let the last one go.
      if (audio.src.startsWith("blob:")) URL.revokeObjectURL(audio.src);
      audio.src = url;
      await audio.play();
    } catch (error) {
      if (sequence !== this.loadSequence) return;
      this.playing = false;
      this.error = error instanceof Error ? error.message : String(error);
    }
  }

  toggle(): void {
    const audio = this.audio;
    if (!audio || !this.current) return;
    if (audio.paused) void audio.play().catch(() => { this.playing = false; });
    else audio.pause();
  }

  pause(): void {
    this.audio?.pause();
  }

  /** The next track; at the end of the queue it stops (`ended`) or wraps (asked for). */
  async next(ended = false): Promise<void> {
    if (this.index + 1 < this.queue.length) return this.load(this.index + 1);
    if (ended) {
      this.playing = false;
      this.positionMs = 0;
      return;
    }
    return this.load(0);
  }

  /** Back to the start of the track, or the previous one when near the start. */
  async previous(): Promise<void> {
    if (this.positionMs > 3000 && this.audio) {
      this.audio.currentTime = 0;
      return;
    }
    return this.load(Math.max(0, this.index - 1));
  }

  seek(offsetMs: number): void {
    const audio = this.audio;
    if (!audio || !this.current) return;
    const limit = Number.isFinite(audio.duration) ? audio.duration : Infinity;
    audio.currentTime = Math.max(0, Math.min(limit, audio.currentTime + offsetMs / 1000));
  }

  stop(): void {
    this.loadSequence++;
    this.audio?.pause();
    if (this.audio) this.audio.removeAttribute("src");
    this.queue = [];
    this.index = 0;
    this.playing = false;
    this.positionMs = 0;
    this.durationMs = 0;
  }
}

export const localPlayer = new LocalPlayer();
