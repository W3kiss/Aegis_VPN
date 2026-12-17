<script lang="ts">
  import { vpn } from '$lib/store.svelte';
  import { splitFlag } from '$lib/format';
  import { countryCode } from '$lib/map';
  import Icon from './Icon.svelte';
  import Telemetry from './Telemetry.svelte';
  import WorldMap from './WorldMap.svelte';

  const phase = $derived(vpn.snap.phase);
  const server = $derived(vpn.selectedServer);
  const where = $derived(server ? splitFlag(server.name) : null);
  const code = $derived(server ? countryCode(server.name) : null);
  const on = $derived(phase === 'connected');

  const buttonLabel = $derived(
    phase === 'disconnected' || phase === 'blocked' ? 'Подключиться' : phase === 'connected' ? 'Отключиться' : 'Отменить'
  );
  const busyPhase = $derived(phase === 'connecting' || phase === 'reconnecting');
</script>

<section class="stage" class:connected={on} class:busyp={busyPhase}>
  <div class="glow" aria-hidden="true"></div>
  <WorldMap {code} {on} />

  <div class="top">
    {#if server && where}
      <div class="title">
        <span class="flag">{where.flag ?? '🌐'}</span>
        <h1>{where.label}</h1>
      </div>
      <p class="sub">{server.protocol.toUpperCase()} · {server.transport}</p>
    {:else}
      <div class="title"><h1>Нет сервера</h1></div>
      <p class="sub">Добавь подписку или ссылку справа</p>
    {/if}

    <button class="glass" class:danger={on} onclick={() => vpn.toggle()} disabled={vpn.busy || (!server && phase === 'disconnected') || (!vpn.snap.corePresent && phase === 'disconnected')}>
      {#if busyPhase}<span class="spin"></span>{:else}<Icon name="power" size={18} />{/if}
      {buttonLabel}
    </button>

    {#if vpn.snap.error}
      <p class="note err" role="alert"><Icon name="alert" size={15} /><span>{vpn.snap.error}</span></p>
    {/if}
    {#if !vpn.snap.corePresent}
      <p class="note err" role="alert"><Icon name="alert" size={15} /><span>Не найдено ядро sing-box. Переустанови Aegis через установщик или запусти scripts/fetch-core.</span></p>
    {/if}
    {#if vpn.snap.killswitchEngaged && phase === 'disconnected'}
      <p class="note warn">
        <Icon name="lock" size={15} /><span>Kill switch ещё блокирует сеть.</span>
        <button class="link" onclick={() => vpn.recover()}>Вернуть интернет</button>
      </p>
    {/if}
  </div>

  <div class="foot"><Telemetry /></div>
</section>

<style>
  .stage {
    position: relative;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    border-radius: var(--radius);
    overflow: hidden;
    background: color-mix(in srgb, var(--bg) 40%, transparent);
    border: var(--panel-border);
    box-shadow: var(--panel-shadow);
    transition: border-color var(--ease), box-shadow var(--ease);
  }
  .glow {
    position: absolute;
    inset: 0;
    background: radial-gradient(70% 55% at 50% -8%, rgba(var(--glow), 0.3), transparent 70%);
    opacity: 0.45;
    transition: opacity 0.8s ease;
    pointer-events: none;
  }
  .connected .glow { opacity: 1; }
  .busyp .glow { opacity: 0.75; animation: breathe 1.8s ease-in-out infinite alternate; }
  @keyframes breathe { to { opacity: 0.4; } }

  .top {
    position: relative;
    z-index: 2;
    padding: 22px 24px 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    text-align: center;
  }
  .title { display: flex; align-items: center; gap: 14px; }
  .flag {
    width: 50px;
    height: 36px;
    display: grid;
    place-items: center;
    font-size: 26px;
    border-radius: 8px;
    background: var(--btn-glass);
    border: 1px solid rgba(255, 255, 255, 0.12);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.3);
  }
  h1 { margin: 0; font-size: clamp(22px, 3.4vw, 32px); font-weight: 700; letter-spacing: -0.01em; }
  .sub { margin: 0; color: var(--muted); font-size: 13px; }

  .glass {
    margin-top: 10px;
    width: min(380px, 100%);
    height: 44px;
    border-radius: 12px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    font-weight: 600;
    color: var(--text);
    background: var(--btn-glass);
    border: 1px solid rgba(255, 255, 255, 0.16);
    -webkit-backdrop-filter: blur(16px) saturate(160%);
    backdrop-filter: blur(16px) saturate(160%);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18), 0 8px 24px rgba(0, 0, 0, 0.28);
    transition: transform 0.2s, background 0.3s, border-color 0.3s, box-shadow 0.3s;
  }
  .glass:hover:not(:disabled) {
    transform: translateY(-1px);
    border-color: rgba(var(--glow), 0.6);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.24), 0 10px 30px rgba(var(--glow), 0.28);
  }
  .glass:active:not(:disabled) { transform: translateY(0) scale(0.99); }
  .glass:disabled { opacity: 0.5; cursor: not-allowed; }
  .glass:not(.danger) {
    background: linear-gradient(var(--btn-glass), var(--btn-glass)), var(--accent-grad);
    background-blend-mode: normal;
    color: var(--accent-ink);
    border-color: rgba(255, 255, 255, 0.3);
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid rgba(255, 255, 255, 0.35);
    border-top-color: currentColor;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }

  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 6px 0 0;
    padding: 8px 12px;
    border-radius: 10px;
    font-size: 12.5px;
    max-width: 520px;
    text-align: left;
    background: color-mix(in srgb, var(--warn) 14%, rgba(0, 0, 0, 0.35));
    color: var(--warn);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
  }
  .note.err { background: color-mix(in srgb, var(--bad) 16%, rgba(0, 0, 0, 0.35)); color: color-mix(in srgb, var(--bad) 75%, #fff); }
  .note :global(svg) { flex: none; margin-top: 1px; }
  .link { color: var(--text); text-decoration: underline; margin-left: 6px; white-space: nowrap; }

  .foot { position: relative; z-index: 2; padding: 0 14px 14px; }
</style>
