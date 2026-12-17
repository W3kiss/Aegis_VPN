<script lang="ts">
  import { vpn } from '$lib/store.svelte';
  import type { ThemeId } from '$lib/types';

  let { compact = false }: { compact?: boolean } = $props();

  const themes: { id: ThemeId; name: string; note: string; swatch: string }[] = [
    { id: 'emerald', name: 'Proton Emerald', note: 'графит и изумруд', swatch: 'linear-gradient(135deg,#14151a 40%,#10b981)' },
    { id: 'glass', name: 'Liquid Glass', note: 'жидкое стекло', swatch: 'linear-gradient(135deg,#0b1a46,#4cc9f0 55%,#7b8cff)' },
    { id: 'starlight', name: 'Starlight', note: 'глубокий космос', swatch: 'linear-gradient(135deg,#06051a 30%,#8b5cf6 65%,#38bdf8)' },
    { id: 'crimson', name: 'Cyber Crimson', note: 'обсидиан и неон', swatch: 'linear-gradient(135deg,#0d0d0f 35%,#ff3b4e 70%,#ffb020)' }
  ];

  const current = $derived(vpn.snap.settings.theme);
</script>

<div class="grid" class:compact role="radiogroup" aria-label="Тема оформления">
  {#each themes as t (t.id)}
    <button class="card" class:on={current === t.id} role="radio" aria-checked={current === t.id} onclick={() => vpn.setTheme(t.id)}>
      <span class="sw" style:background={t.swatch}></span>
      <span class="txt"><strong>{t.name}</strong>{#if !compact}<small>{t.note}</small>{/if}</span>
    </button>
  {/each}
</div>

<style>
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .grid.compact { grid-template-columns: 1fr; }
  .card { display: flex; align-items: center; gap: 10px; padding: 8px; border-radius: 12px; border: 1px solid var(--line); background: var(--panel-2); text-align: left; transition: transform 0.2s, border-color 0.3s, background 0.3s; }
  .card:hover { transform: translateY(-1px); border-color: color-mix(in srgb, var(--accent) 60%, var(--line)); }
  .card.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent), 0 6px 20px rgba(var(--glow), 0.25); }
  .sw { width: 38px; height: 38px; border-radius: 10px; flex: none; border: 1px solid rgba(255, 255, 255, 0.14); }
  .txt { display: flex; flex-direction: column; min-width: 0; }
  strong { font-size: 13px; white-space: nowrap; }
  small { color: var(--muted); font-size: 11.5px; }
</style>
