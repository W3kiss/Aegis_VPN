<script lang="ts">
  import { api } from '$lib/api';
  import { formatBytes, formatDate } from '$lib/format';
  import { vpn } from '$lib/store.svelte';
  import Icon from './Icon.svelte';

  let refreshing = $state<string | null>(null);

  async function refresh(id: string) {
    refreshing = id;
    const r = await vpn.run(() => api.refreshSubscription(id));
    refreshing = null;
    if (r) vpn.notify(`Обновлено: ${r.added} серверов${r.skipped.length ? `, пропущено ${r.skipped.length}` : ''}`);
  }

  const count = (id: string) => vpn.snap.servers.filter((s) => s.sub_id === id).length;
  const pct = (used: number | null, total: number | null) =>
    used != null && total ? Math.min(100, (used / total) * 100) : 0;
</script>

<div class="wrap">
  <div class="tools">
    <button class="primary" onclick={() => (vpn.importOpen = true)}><Icon name="plus" size={16} />Добавить</button>
  </div>

  {#if vpn.snap.subscriptions.length === 0}
    <div class="empty">
      <div class="art"><Icon name="link" size={32} /></div>
      <h3>Подписок нет</h3>
      <p>Добавь ссылку вида <code>https://…/sub/токен</code>.</p>
    </div>
  {:else}
    <ul>
      {#each vpn.snap.subscriptions as sub (sub.id)}
        <li class="card">
          <div class="top">
            <div>
              <h3>{sub.name}</h3>
              <small>{count(sub.id)} серверов · обновлено {formatDate(sub.updated_at)}</small>
            </div>
            <div class="actions">
              <button aria-label="Обновить подписку" class:spin={refreshing === sub.id} disabled={refreshing !== null} onclick={() => refresh(sub.id)}><Icon name="refresh" size={17} /></button>
              <button aria-label="Удалить подписку" class="del" onclick={() => vpn.run(() => api.removeSubscription(sub.id))}><Icon name="trash" size={17} /></button>
            </div>
          </div>
          {#if sub.total}
            <div class="bar" role="progressbar" aria-valuenow={Math.round(pct(sub.used, sub.total))} aria-valuemin="0" aria-valuemax="100">
              <span style:width="{pct(sub.used, sub.total)}%"></span>
            </div>
            <div class="usage">
              <span>{formatBytes(sub.used ?? 0)} из {formatBytes(sub.total)}</span>
              {#if sub.expire}<span>до {formatDate(sub.expire)}</span>{/if}
            </div>
          {:else if sub.expire}
            <div class="usage"><span>Действует до {formatDate(sub.expire)}</span></div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 10px; }
  .tools { display: flex; justify-content: flex-end; }
  .primary { height: 38px; padding: 0 14px; border-radius: 10px; display: inline-flex; align-items: center; gap: 7px; font-weight: 600; background: var(--accent-grad); color: var(--accent-ink); white-space: nowrap; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .card { background: var(--panel-2); border-radius: 14px; padding: 14px 16px; }
  .top { display: flex; justify-content: space-between; gap: 12px; }
  h3 { margin: 0; font-size: 15px; }
  small { color: var(--muted); }
  .actions { display: flex; gap: 4px; }
  .actions button { padding: 8px; border-radius: 9px; color: var(--muted); }
  .actions button:hover:not(:disabled) { background: var(--bg); color: var(--text); }
  .actions .del:hover { color: var(--bad); }
  .spin :global(svg) { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .bar { height: 6px; border-radius: 4px; background: var(--bg); margin-top: 12px; overflow: hidden; }
  .bar span { display: block; height: 100%; border-radius: 4px; background: var(--accent-grad); }
  .usage { display: flex; justify-content: space-between; margin-top: 6px; font-size: 12px; color: var(--muted); }
  .empty { margin: auto; text-align: center; display: flex; flex-direction: column; align-items: center; gap: 6px; }
  .empty h3 { margin-top: 10px; }
  .empty p { margin: 0; color: var(--muted); }
  .art { width: 68px; height: 68px; border-radius: 20px; display: grid; place-items: center; color: var(--accent-2); background: color-mix(in srgb, var(--accent) 16%, transparent); }
  code { background: var(--panel-2); padding: 1px 6px; border-radius: 6px; font-size: 12px; }
</style>
