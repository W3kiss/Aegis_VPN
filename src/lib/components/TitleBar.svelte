<script lang="ts">
  import { windowAction } from '$lib/api';
  import Icon from './Icon.svelte';
</script>

<header class="bar" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <svg width="18" height="18" viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="lg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stop-color="var(--accent-2)" /><stop offset="1" stop-color="var(--accent)" />
        </linearGradient>
      </defs>
      <path d="M32 4 8 14v17c0 15 10 26 24 29 14-3 24-14 24-29V14z" fill="url(#lg)" />
      <path d="m22 32 7 7 14-15" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
    <span data-tauri-drag-region>Aegis VPN</span>
  </div>
  <div class="controls">
    <button aria-label="Свернуть" onclick={() => windowAction('minimize')}><Icon name="minus" size={16} /></button>
    <button aria-label="Развернуть" onclick={() => windowAction('toggleMaximize')}><Icon name="square" size={13} /></button>
    <button class="close" aria-label="Скрыть в трей" onclick={() => windowAction('hide')}><Icon name="x" size={16} /></button>
  </div>
</header>

<style>
  .bar {
    height: 38px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: 14px;
    background: transparent;
    position: relative;
    z-index: 5;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    font-weight: 600;
    font-size: 13px;
    letter-spacing: 0.2px;
    color: var(--muted);
  }
  .controls {
    display: flex;
    height: 100%;
  }
  .controls button {
    width: 46px;
    display: grid;
    place-items: center;
    color: var(--muted);
    transition: background 0.15s, color 0.15s;
  }
  .controls button:hover {
    background: var(--panel-2);
    color: var(--text);
  }
  .controls .close:hover {
    background: #e5484d;
    color: #fff;
  }
</style>
