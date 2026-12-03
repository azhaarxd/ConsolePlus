<script lang="ts">
  import type { UserProfile } from "../../state/deck.svelte";
  let { profile }: { profile: UserProfile } = $props();
</script>

{#if profile.id === "player-one"}
  {#if profile.avatarUrl}
    <img src={profile.avatarUrl} alt="" draggable="false" />
  {:else}
    <svg viewBox="0 0 190 190" fill="none" aria-hidden="true">
      <path fill="#23252a" stroke="#f8f8fa" stroke-width="3" d="M14 42 19 33 56 48 103 34 100 41 118 35 113 45 132 49 167 33 174 42 161 84 166 121 180 121 166 132 178 132 159 144 169 147C148 158 116 172 95 172S43 159 27 151L32 148 14 136 27 136 13 123 28 123 32 83Z"/>
      <path fill="#fff" d="M19 43 49 57 38 62 42 65 34 69 36 72 32 77ZM168 42 140 56 151 58 146 62 155 67 152 70 157 75ZM73 116 87 121Q84 131 78 128 73 126 73 116ZM115 116 101 121Q103 132 110 128 115 126 115 116ZM78 137Q94 131 111 136 113 139 102 145 92 154 78 139Z"/>
    </svg>
  {/if}
{:else if profile.id === "player-two"}
  <img src={profile.avatarUrl ?? "/console/astro-avatar.webp"} alt="" draggable="false" />
{:else}
  {#if profile.avatarUrl}
    <img src={profile.avatarUrl} alt="" draggable="false" />
  {:else}
    <svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="35" r="17" fill="currentColor"/><path d="M17 84a33 33 0 0 1 66 0" fill="currentColor"/></svg>
  {/if}
{/if}

<style>
  svg, img { display: block; width: 100%; height: 100%; border-radius: inherit; object-fit: cover; }
</style>
