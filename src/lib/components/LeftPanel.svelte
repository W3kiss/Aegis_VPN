<script lang="ts">
  import { vpn, type Nav, type ProtoFilter } from '$lib/store.svelte';
  import Icon from './Icon.svelte';
  import Logs from './Logs.svelte';
  import ServerList from './ServerList.svelte';
  import Subscriptions from './Subscriptions.svelte';

  let search: HTMLInputElement | undefined = $state();

  const navs: { id: Nav; label: string; icon: 'server' | 'link' | 'terminal' }[] = [
    { id: 'servers', label: 'Серверы', icon: 'server' },
    { id: 'subscriptions', label: 'Подписки', icon: 'link' },
    { id: 'logs', label: 'Журнал', icon: 'terminal' }
  ];

  const filters = $derived<{ id: ProtoFilter; label: string }[]>([
    { id: 'all', label: 'Все' },
    { id: 'vless', label: 'VLESS' },
    { id: 'trojan', label: 'Trojan' },
    { id: 'hysteria2', label: 'Hysteria2' },
    ...(vpn.hasOther ? [{ id: 'other' as ProtoFilter, label: 'Другие' }] : [])
  ]);

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      vpn.nav = 'servers';
      search?.focus();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<aside class="left surface">
  <div class="search">
    <Icon name="search" size={16} />
    <input bind:this={search} bind:value={vpn.query} placeholder="Поиск сервера" aria-label="Поиск сервера" spellcheck="false" onfocus={() => (vpn.nav = 'servers')} />
    <kbd>Ctrl F</kbd>
    <button class="ping" onclick={() => vpn.measure()} disabled={vpn.pinging || vpn.active || vpn.snap.servers.length === 0} title={vpn.active ? 'Пинг доступен при отключённом VPN' : 'Проверить задержку'} aria-label="Проверить задержку">
      <Icon name="bolt" size={16} />
    </button>
  </div>

  <nav aria-label="Разделы">
    {#each navs as n (n.id)}
      <button class="nav" class:on={vpn.nav === n.id} aria-current={vpn.nav === n.id ? 'page' : undefined} onclick={() => (vpn.nav = n.id)}>
        <i class="bar"></i><Icon name={n.icon} size={17} /><span>{n.label}</span>
        {#if n.id === 'subscriptions' && vpn.snap.subscriptions.length}<em class="num">{vpn.snap.subscriptions.length}</em>{/if}
      </button>
    {/each}
  </nav>

  {#if vpn.nav === 'servers'}
    <div class="tabs" role="tablist" aria-label="Протокол">
      {#each filters as f (f.id)}
        <button role="tab" aria-selected={vpn.filter === f.id} class:on={vpn.filter === f.id} onclick={() => (vpn.filter = f.id)}>{f.label}</button>
      {/each}
    </div>

    <button class="quick" onclick={() => vpn.quick()} disabled={vpn.busy || vpn.active || vpn.snap.servers.length === 0}>
      <span class="bolt"><Icon name="bolt" size={18} /></span>
      <span class="q-txt"><strong>Быстрый сервер</strong><small>{vpn.pinging ? 'Измеряю задержку…' : 'Лучший по задержке'}</small></span>
    </button>
  {/if}

  <div class="scroll" class:pad={vpn.nav !== 'servers'}>
    {#if vpn.nav === 'servers'}<ServerList />
    {:else if vpn.nav === 'subscriptions'}<Subscriptions />
    {:else}<Logs />{/if}
  </div>
</aside>

<style>
  .left { display: flex; flex-direction: column; gap: 10px; padding: 12px; min-height: 0; min-width: 0; }
  .search { display: flex; align-items: center; gap: 8px; height: 40px; padding: 0 6px 0 12px; border-radius: 12px; background: var(--panel-2); border: 1px solid var(--line); color: var(--muted); transition: border-color 0.3s, background 0.3s; }
  .search:focus-within { border-color: var(--accent); }
  .search input { flex: 1; min-width: 0; background: none; border: 0; outline: none; color: var(--text); }
  .search input::placeholder { color: var(--muted); }
  kbd { font-family: var(--font); font-size: 10.5px; padding: 2px 6px; border-radius: 6px; background: color-mix(in srgb, var(--bg) 50%, transparent); color: var(--muted); }
  .search:focus-within kbd { display: none; }
  .ping { width: 30px; height: 30px; border-radius: 8px; display: grid; place-items: center; color: var(--accent-2); transition: background 0.2s; }
  .ping:hover:not(:disabled) { background: var(--panel-3); }
  .ping:disabled { opacity: 0.4; cursor: default; }

  nav { display: flex; flex-direction: column; gap: 2px; }
  .nav { position: relative; display: flex; align-items: center; gap: 10px; height: 38px; padding: 0 12px; border-radius: 10px; color: var(--muted); font-weight: 600; text-align: left; transition: background 0.25s, color 0.25s; }
  .nav:hover { color: var(--text); background: color-mix(in srgb, var(--panel-2) 60%, transparent); }
  .nav.on { color: var(--text); background: var(--panel-2); }
  .nav .bar { position: absolute; left: 0; top: 9px; bottom: 9px; width: 3px; border-radius: 3px; background: var(--accent-grad); transform: scaleY(0); transition: transform 0.25s; }
  .nav.on .bar { transform: scaleY(1); }
  .nav em { margin-left: auto; font-style: normal; font-size: 11px; padding: 1px 7px; border-radius: 8px; background: var(--panel-3); color: var(--text); }

  .tabs { display: flex; gap: 14px; padding: 2px 6px 0; border-bottom: 1px solid var(--line); overflow-x: auto; scrollbar-width: none; }
  .tabs button { position: relative; padding: 8px 0 10px; color: var(--muted); font-weight: 600; font-size: 13px; white-space: nowrap; transition: color 0.25s; }
  .tabs button::after { content: ''; position: absolute; left: 0; right: 0; bottom: -1px; height: 2px; border-radius: 2px; background: var(--accent-grad); transform: scaleX(0); transition: transform 0.25s; }
  .tabs button:hover { color: var(--text); }
  .tabs button.on { color: var(--text); }
  .tabs button.on::after { transform: scaleX(1); }

  .quick { display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: 12px; text-align: left; background: color-mix(in srgb, var(--panel-2) 70%, transparent); border: 1px solid var(--line); transition: transform 0.2s, border-color 0.3s, background 0.3s; }
  .quick:hover:not(:disabled) { border-color: color-mix(in srgb, var(--accent) 60%, var(--line)); transform: translateY(-1px); }
  .quick:disabled { opacity: 0.5; cursor: default; }
  .bolt { width: 36px; height: 36px; border-radius: 10px; display: grid; place-items: center; color: var(--accent-ink); background: var(--accent-grad); box-shadow: 0 6px 18px rgba(var(--glow), 0.35); }
  .q-txt { display: flex; flex-direction: column; }
  .q-txt strong { font-size: 13.5px; }
  .q-txt small { color: var(--muted); font-size: 11.5px; }

  .scroll { flex: 1; min-height: 0; overflow-y: auto; margin: 0 -6px; padding: 0 6px; }
  .scroll.pad { padding-top: 4px; }
</style>
