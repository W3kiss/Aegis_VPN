<script lang="ts">
  import { api } from '$lib/api';
  import { splitFlag } from '$lib/format';
  import { vpn } from '$lib/store.svelte';
  import Icon from './Icon.svelte';

  function tone(ms: number | null | undefined) {
    if (ms == null) return 'none';
    return ms < 90 ? 'ok' : ms < 180 ? 'warn' : 'bad';
  }
</script>

{#if vpn.snap.servers.length === 0}
  <div class="empty">
    <div class="art"><Icon name="globe" size={30} /></div>
    <h3>Пока нет серверов</h3>
    <p>Вставь ссылку на подписку или <code>vless://</code>, <code>trojan://</code>, <code>hy2://</code>.</p>
    <button class="primary" onclick={() => (vpn.importOpen = true)}><Icon name="clipboard" size={16} />Импортировать</button>
  </div>
{:else}
  <ul class="list">
    {#each vpn.filtered as s (s.id)}
      {@const f = splitFlag(s.name)}
      {@const ms = vpn.pings[s.id]}
      <li>
        <div class="item" class:sel={s.id === vpn.snap.selected} role="button" tabindex="0" onclick={() => vpn.select(s.id)} onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && vpn.select(s.id)}>
          <span class="flag">{f.flag ?? '🌐'}</span>
          <span class="info">
            <span class="name">{f.label}</span>
            <span class="meta">{s.protocol.toUpperCase()} · {s.transport}</span>
          </span>
          {#if s.id in vpn.pings}
            <span class="ping num" data-tone={tone(ms)}>{ms == null ? '—' : `${ms} мс`}</span>
          {/if}
          <button class="del" aria-label="Удалить сервер" onclick={(e) => { e.stopPropagation(); vpn.run(() => api.removeServer(s.id)); }}>
            <Icon name="trash" size={14} />
          </button>
        </div>
      </li>
    {:else}
      <li class="none">Ничего не найдено</li>
    {/each}
  </ul>
{/if}

<style>
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .item {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 8px 10px;
    border-radius: 12px;
    border: 1px solid transparent;
    cursor: pointer;
    transition: background 0.25s, border-color 0.25s, transform 0.2s;
  }
  .item:hover { background: var(--panel-2); transform: translateX(2px); }
  .item.sel { background: color-mix(in srgb, var(--accent) 14%, var(--panel-2)); border-color: color-mix(in srgb, var(--accent) 55%, transparent); }
  .flag { width: 34px; height: 24px; border-radius: 6px; display: grid; place-items: center; font-size: 19px; background: color-mix(in srgb, var(--bg) 60%, transparent); flex: none; }
  .info { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .name { font-weight: 600; font-size: 13.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .meta { color: var(--muted); font-size: 11.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ping { font-size: 11.5px; font-weight: 600; padding: 2px 7px; border-radius: 7px; background: color-mix(in srgb, var(--bg) 55%, transparent); color: var(--muted); }
  .ping[data-tone='ok'] { color: var(--ok); }
  .ping[data-tone='warn'] { color: var(--warn); }
  .ping[data-tone='bad'] { color: var(--bad); }
  .del { color: var(--muted); padding: 5px; border-radius: 7px; opacity: 0; transition: opacity 0.2s, color 0.2s; }
  .item:hover .del, .item:focus-within .del { opacity: 1; }
  .del:hover { color: var(--bad); }
  .none { color: var(--muted); text-align: center; padding: 22px; }

  .empty { text-align: center; padding: 24px 8px; display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .art { width: 60px; height: 60px; border-radius: 18px; display: grid; place-items: center; color: var(--accent-2); background: color-mix(in srgb, var(--accent) 16%, transparent); }
  .empty h3 { margin: 8px 0 0; font-size: 15px; }
  .empty p { margin: 0 0 6px; color: var(--muted); font-size: 12.5px; }
  .primary { height: 36px; padding: 0 14px; border-radius: 10px; display: inline-flex; align-items: center; gap: 7px; font-weight: 600; background: var(--accent-grad); color: var(--accent-ink); }
  code { background: var(--panel-2); padding: 1px 5px; border-radius: 6px; font-size: 11.5px; }
</style>
