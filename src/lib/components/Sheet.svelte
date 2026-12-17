<script lang="ts">
  import type { Snippet } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import Icon from './Icon.svelte';

  let { title, subtitle, onclose, children }: { title: string; subtitle?: string; onclose: () => void; children: Snippet } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />

<div class="scrim" role="presentation" onclick={onclose} transition:fade={{ duration: 180 }}></div>
<div class="sheet surface" role="dialog" aria-modal="true" aria-label={title} transition:fly={{ x: 440, duration: 280, opacity: 1 }}>
  <header>
    <div><h2>{title}</h2>{#if subtitle}<p>{subtitle}</p>{/if}</div>
    <button onclick={onclose} aria-label="Закрыть"><Icon name="x" size={18} /></button>
  </header>
  <div class="body">{@render children()}</div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 40; background: rgba(4, 4, 10, 0.55); }
  .sheet { position: fixed; z-index: 41; right: 12px; top: 12px; bottom: 12px; width: min(440px, calc(100vw - 24px)); display: flex; flex-direction: column; padding: 18px; -webkit-backdrop-filter: blur(28px) saturate(160%); backdrop-filter: blur(28px) saturate(160%); background: color-mix(in srgb, var(--panel-bg) 88%, var(--bg)); }
  header { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; margin-bottom: 14px; }
  h2 { margin: 0; font-size: 18px; }
  p { margin: 2px 0 0; color: var(--muted); font-size: 12.5px; }
  header button { padding: 7px; border-radius: 9px; color: var(--muted); transition: background 0.2s, color 0.2s; }
  header button:hover { background: var(--panel-3); color: var(--text); }
  .body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
</style>
