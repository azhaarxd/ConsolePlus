<script lang="ts">
  import { onMount } from "svelte";

  let {
    count = 24,
    intensity = 0.26,
  }: {
    count?: number;
    intensity?: number;
  } = $props();

  let canvasEl = $state<HTMLCanvasElement | null>(null);

  function createSoftSprite(colorInner: string, colorMid: string): HTMLCanvasElement {
    const s = document.createElement("canvas");
    s.width = 24;
    s.height = 24;
    const c = s.getContext("2d");
    if (!c) return s;
    const g = c.createRadialGradient(12, 12, 0, 12, 12, 12);
    g.addColorStop(0, colorInner);
    g.addColorStop(0.4, colorMid);
    g.addColorStop(1, "rgba(0,0,0,0)");
    c.fillStyle = g;
    c.beginPath();
    c.arc(12, 12, 12, 0, Math.PI * 2);
    c.fill();
    return s;
  }

  onMount(() => {
    const canvas = canvasEl;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;

    const resize = () => {
      // Soft sprites remain legible at half resolution and use a quarter of the fill area.
      canvas.width = Math.max(1, Math.round(window.innerWidth / 2));
      canvas.height = Math.max(1, Math.round(window.innerHeight / 2));
    };
    resize();
    window.addEventListener("resize", resize, { passive: true });

    const goldSprite = createSoftSprite(
      "rgba(255, 238, 186, 0.95)",
      "rgba(245, 179, 66, 0.35)"
    );
    const iceSprite = createSoftSprite(
      "rgba(241, 245, 249, 0.92)",
      "rgba(148, 197, 255, 0.32)"
    );

    const motes = Array.from({ length: count }, (_, i) => ({
      x: Math.random() * canvas.width * 0.86,
      y: Math.random() * canvas.height * 0.78,
      vx: 0.1 + (i % 5) * 0.045,
      vy: -0.06 - (i % 4) * 0.03,
      size: i % 6 === 0 ? 14 + (i % 4) * 4 : 4.5 + (i % 4) * 2.2,
      phase: Math.random() * Math.PI * 2,
      speed: 0.011 + (i % 5) * 0.0035,
      warm: i % 2 === 0,
    }));

    let raf = 0;
    let lastFrame = 0;
    const render = (now: number) => {
      raf = requestAnimationFrame(render);
      if (now - lastFrame < 1000 / 30) return;
      lastFrame = now;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.save();
      ctx.globalCompositeOperation = "lighter";
      for (const m of motes) {
        m.x += m.vx;
        m.y += m.vy;
        m.phase += m.speed;

        if (m.x > canvas.width * 0.92) m.x = -16;
        if (m.y < -16) m.y = canvas.height * 0.82;

        const twinkle =
          (0.3 + 0.7 * (0.5 + 0.5 * Math.sin(m.phase))) *
          intensity *
          (m.size > 12 ? 0.45 : 1);
        ctx.globalAlpha = Math.min(1, twinkle);
        ctx.drawImage(
          m.warm ? goldSprite : iceSprite,
          m.x - m.size * 0.5,
          m.y - m.size * 0.5,
          m.size,
          m.size
        );
      }
      ctx.restore();
    };
    raf = requestAnimationFrame(render);

    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", resize);
    };
  });
</script>

<canvas bind:this={canvasEl} class="ambient-motes" aria-hidden="true"></canvas>

<style>
  .ambient-motes {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    z-index: 2;
  }
</style>
