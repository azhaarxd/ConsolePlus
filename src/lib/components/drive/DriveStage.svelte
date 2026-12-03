<script lang="ts">
  import { onMount } from "svelte";
  import { deck } from "../../state/deck.svelte";
  import type { DriveScene, DriveSceneMode } from "../../graphics/driveScene";

  // The 3D laptop, cable and drive. Three.js loads on first use, not at startup.
  let { mode, connected = false }: { mode: DriveSceneMode; connected?: boolean } = $props();

  let canvas: HTMLCanvasElement;
  let scene = $state<DriveScene | null>(null);

  onMount(() => {
    let gone = false;
    let created: DriveScene | null = null;
    import("../../graphics/driveScene")
      .then(({ createDriveScene }) => {
        if (gone) return;
        created = createDriveScene(canvas, { mode, still: deck.effectsMode === "off" });
        scene = created;
      })
      .catch((error) => console.error("Console+: drive scene", error));
    return () => {
      gone = true;
      created?.dispose();
    };
  });

  $effect(() => {
    if (connected) scene?.connect();
  });
</script>

<canvas class="drive-stage" class:ready={scene !== null} bind:this={canvas} aria-hidden="true"></canvas>

<style>
  .drive-stage {
    display: block;
    width: 100%;
    height: 100%;
    opacity: 0;
    transition: opacity 500ms ease-out;
  }

  .drive-stage.ready {
    opacity: 1;
  }
</style>
