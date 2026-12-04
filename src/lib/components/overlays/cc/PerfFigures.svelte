<script lang="ts">
  // The Performance card's live figures, read once a second while the card shows.
  import { onMount } from "svelte";
  import { perf_snapshot, type PerfSnapshot } from "../../../api";
  import { gibText, gpuLine, mainGpu, percentText, poll, tempText } from "./perfText";

  let snapshot = $state<PerfSnapshot | null>(null);
  const gpu = $derived(snapshot ? mainGpu(snapshot) : undefined);

  onMount(() => poll(perf_snapshot, (value) => (snapshot = value)));
</script>

<div class="perf-figures">
  <div><span>CPU</span><strong>{percentText(snapshot?.cpuPercent)}</strong><em>{tempText(snapshot?.cpuTemp)}</em></div>
  <div><span>GPU</span><strong>{gpu?.asleep ? "Idle" : percentText(gpu?.busyPercent)}</strong><em>{gpu ? (gpu.asleep ? "Asleep" : tempText(gpu.temp) || gpuLine(gpu)) : ""}</em></div>
  <div><span>RAM</span><strong>{snapshot ? gibText(snapshot.memoryUsed) : "–"}</strong><em>{snapshot ? `of ${gibText(snapshot.memoryTotal)}` : ""}</em></div>
</div>

<style>
  .perf-figures { display: flex; flex-direction: column; gap: 14px; margin: 14px 0 auto; }
  .perf-figures div { display: grid; grid-template-columns: 52px 1fr; grid-template-rows: auto auto; column-gap: 8px; }
  .perf-figures span {
    grid-row: span 2; align-self: center;
    font-size: calc(12px * var(--text-scale, 1)); letter-spacing: 0.08em; color: var(--text-muted);
  }
  .perf-figures strong { font-size: calc(26px * var(--text-scale, 1)); font-weight: 300; font-variant-numeric: tabular-nums; }
  .perf-figures em { font-style: normal; font-size: calc(12px * var(--text-scale, 1)); color: var(--text-secondary); }
</style>
