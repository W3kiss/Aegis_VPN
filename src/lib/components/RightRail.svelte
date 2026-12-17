<script lang="ts">
  import { vpn } from '$lib/store.svelte';
  import Icon from './Icon.svelte';
  import ThemePicker from './ThemePicker.svelte';

  const ks = $derived(vpn.snap.settings.kill_switch);
  const splitOn = $derived(vpn.snap.settings.split_mode !== 'off');
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (vpn.themeOpen = false)} />

<aside class="rail" aria-label="Быстрые функции">
  <button class="tile" class:active={ks} onclick={() => vpn.saveSettings({ kill_switch: !ks })} aria-pressed={ks} title="Блокирует интернет, если VPN отключился">
    <span class="ico"><Icon name="lock" size={24} />{#if ks}<i class="dot"></i>{/if}</span>
    <span class="lbl">Kill switch</span>
    <small>{ks ? 'Вкл' : 'Выкл'}</small>
  </button>

  <button class="tile" class:active={splitOn} onclick={() => (vpn.drawer = 'split')}>
    <span class="ico"><Icon name="split" size={24} />{#if vpn.splitCount}<b class="badge num" class:off={!splitOn}>{vpn.splitCount}</b>{/if}</span>
    <span class="lbl">Маршрутизация</span>
    <small>{splitOn ? (vpn.snap.settings.split_mode === 'bypass' ? 'Исключения' : 'Только выбр.') : 'Выкл'}</small>
  </button>

  <div class="theme-wrap">
    <button class="tile" class:active={vpn.themeOpen} onclick={() => (vpn.themeOpen = !vpn.themeOpen)} aria-expanded={vpn.themeOpen}>
      <span class="ico"><Icon name="palette" size={24} /></span>
      <span class="lbl">Темы</span>
      <small>{({ emerald: 'Emerald', glass: 'Glass', starlight: 'Starlight', crimson: 'Crimson' })[vpn.snap.settings.theme]}</small>
    </button>
    {#if vpn.themeOpen}
      <div class="pop surface">
        <ThemePicker compact />
      </div>
    {/if}
  </div>

  <div class="tile-wrap">
    <button class="tile" class:active={vpn.nav === 'subscriptions'} onclick={() => (vpn.nav = 'subscriptions')}>
      <span class="ico"><Icon name="link" size={24} /></span>
      <span class="lbl">Подписки</span>
      <small>{vpn.snap.subscriptions.length ? `Всего: ${vpn.snap.subscriptions.length}` : 'Нет'}</small>
    </button>
    <button class="add" onclick={() => (vpn.importOpen = true)} aria-label="Добавить подписку или сервер" title="Добавить подписку"><Icon name="plus" size={14} /></button>
  </div>

  <button class="tile" onclick={() => (vpn.drawer = 'settings')}>
    <span class="ico"><Icon name="settings" size={24} /></span>
    <span class="lbl">Настройки</span>
    <small>&nbsp;</small>
  </button>
</aside>

<style>
  .rail { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .tile { position: relative; width: 100%; aspect-ratio: 1 / 0.98; border-radius: 14px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; padding: 6px 4px; background: var(--panel-bg); border: var(--panel-border); box-shadow: var(--panel-shadow); -webkit-backdrop-filter: var(--panel-filter); backdrop-filter: var(--panel-filter); color: var(--muted); transition: transform 0.2s, color 0.3s, border-color 0.3s, background 0.3s, box-shadow 0.3s; }
  .tile:hover { transform: translateY(-2px); color: var(--text); border-color: color-mix(in srgb, var(--accent) 55%, transparent); }
  .tile:active { transform: translateY(0) scale(0.98); }
  .tile.active { color: var(--accent-2); }
  .tile.active .ico { filter: drop-shadow(0 0 10px rgba(var(--glow), 0.65)); }
  .ico { position: relative; display: grid; place-items: center; transition: filter 0.3s; }
  .lbl { font-size: 11px; font-weight: 600; color: var(--text); text-align: center; line-height: 1.15; }
  small { font-size: 10px; color: var(--muted); white-space: nowrap; }
  .dot { position: absolute; right: -4px; top: -3px; width: 9px; height: 9px; border-radius: 50%; background: var(--ok); box-shadow: 0 0 8px var(--ok); }
  .badge { position: absolute; right: -12px; top: -8px; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--accent-grad); color: var(--accent-ink); font-size: 10.5px; display: grid; place-items: center; }
  .badge.off { background: var(--panel-3); color: var(--muted); }

  .theme-wrap, .tile-wrap { position: relative; }
  .add { position: absolute; right: 6px; top: 6px; width: 22px; height: 22px; border-radius: 7px; display: grid; place-items: center; color: var(--accent-ink); background: var(--accent-grad); box-shadow: 0 4px 12px rgba(var(--glow), 0.35); transition: transform 0.2s; }
  .add:hover { transform: scale(1.12); }
  .pop { position: absolute; right: calc(100% + 10px); top: 0; width: 210px; padding: 10px; z-index: 30; animation: pop 0.18s ease; }
  @keyframes pop { from { opacity: 0; transform: translateX(6px) scale(0.98); } }

  @media (max-width: 860px) {
    .rail { flex-direction: row; overflow-x: auto; }
    .tile, .tile-wrap, .theme-wrap { flex: 1 0 84px; aspect-ratio: auto; height: 76px; }
    .pop { right: auto; left: 0; top: auto; bottom: calc(100% + 8px); }
  }
</style>
