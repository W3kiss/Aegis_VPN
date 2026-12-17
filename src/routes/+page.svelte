<script lang="ts">
  import { onMount } from 'svelte';
  import { vpn } from '$lib/store.svelte';
  import CenterStage from '$lib/components/CenterStage.svelte';
  import ImportDialog from '$lib/components/ImportDialog.svelte';
  import LeftPanel from '$lib/components/LeftPanel.svelte';
  import RightRail from '$lib/components/RightRail.svelte';
  import SettingsPanel from '$lib/components/SettingsPanel.svelte';
  import Sheet from '$lib/components/Sheet.svelte';
  import SplitDrawer from '$lib/components/SplitDrawer.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';

  onMount(() => {
    vpn.init();
  });
</script>

<div class="app">
  <TitleBar />
  <main>
    <LeftPanel />
    <CenterStage />
    <RightRail />
  </main>

  {#if vpn.drawer === 'split'}<SplitDrawer />{/if}
  {#if vpn.drawer === 'settings'}
    <Sheet title="Настройки" subtitle="Тема, защита, запуск и сеть" onclose={() => (vpn.drawer = null)}><SettingsPanel /></Sheet>
  {/if}
  {#if vpn.importOpen}<ImportDialog />{/if}
  {#if vpn.toast}
    <div class="toast" class:err={vpn.toast.kind === 'err'} role="status">{vpn.toast.text}</div>
  {/if}
</div>

<style>
  .app { position: relative; z-index: 1; height: 100vh; display: flex; flex-direction: column; }
  main {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: clamp(270px, 27vw, 340px) minmax(0, 1fr) 88px;
    gap: 12px;
    padding: 0 12px 12px;
  }
  .toast { position: fixed; left: 50%; bottom: 22px; transform: translateX(-50%); padding: 11px 18px; border-radius: 12px; background: var(--panel-3); border: 1px solid var(--line); box-shadow: 0 14px 40px rgba(0, 0, 0, 0.45); -webkit-backdrop-filter: blur(16px); backdrop-filter: blur(16px); z-index: 60; animation: up 0.2s; max-width: 80vw; }
  .toast.err { background: color-mix(in srgb, var(--bad) 22%, var(--panel-bg)); border-color: color-mix(in srgb, var(--bad) 55%, transparent); }
  @keyframes up { from { opacity: 0; transform: translate(-50%, 8px); } }

  @media (max-width: 980px) {
    main { grid-template-columns: 270px minmax(0, 1fr) 76px; }
  }
  @media (max-width: 860px) {
    main { grid-template-columns: 250px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr) auto; }
    main > :global(:nth-child(3)) { grid-column: 1 / -1; grid-row: 2; }
  }
  @media (max-width: 640px) {
    main { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(190px, 34%) minmax(0, 1fr) auto; }
    main > :global(:nth-child(3)) { grid-column: 1; grid-row: 3; }
  }
</style>
