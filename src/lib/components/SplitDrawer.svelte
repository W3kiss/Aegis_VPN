<script lang="ts">
  import { api } from '$lib/api';
  import { vpn } from '$lib/store.svelte';
  import type { ProcessEntry, SplitApp, SplitMode } from '$lib/types';
  import Icon from './Icon.svelte';
  import Sheet from './Sheet.svelte';
  import Toggle from './Toggle.svelte';

  let procs = $state<ProcessEntry[]>([]);
  let icons = $state<Record<string, string>>({});
  let loading = $state(false);
  let q = $state('');
  let lastMode = $state<'bypass' | 'only'>('bypass');

  const s = $derived(vpn.snap.settings);
  const mode = $derived(s.split_mode);
  const enabled = $derived(mode !== 'off');
  const key = (n: string) => n.trim().toLowerCase();
  const chosen = $derived(new Set(s.split_apps.map((a) => key(a.name))));

  // выбранные (даже если сейчас не запущены) сверху, затем остальные запущенные
  const rows = $derived.by(() => {
    const running = new Map(procs.map((p) => [key(p.name), p]));
    const picked: ProcessEntry[] = s.split_apps.map((a) => ({ name: a.name, path: a.path ?? running.get(key(a.name))?.path ?? null }));
    const rest = procs.filter((p) => !chosen.has(key(p.name)));
    const needle = q.trim().toLowerCase();
    return [...picked, ...rest].filter((p) => !needle || `${p.name} ${p.path ?? ''}`.toLowerCase().includes(needle));
  });

  $effect(() => {
    if (mode !== 'off') lastMode = mode;
  });

  async function load() {
    loading = true;
    procs = (await vpn.run(() => api.listProcesses())) ?? [];
    loading = false;
    loadIcons([...procs, ...s.split_apps]);
  }

  async function loadIcons(list: { path: string | null }[]) {
    const need = list.map((p) => p.path).filter((p): p is string => !!p && !(p in icons));
    if (need.length === 0) return;
    const got = await api.getAppIcons([...new Set(need)].slice(0, 80)).catch(() => ({}));
    icons = { ...icons, ...got };
  }

  $effect(() => {
    load();
  });

  function setMode(m: SplitMode) {
    vpn.saveSettings({ split_mode: m });
  }

  function toggleApp(p: ProcessEntry) {
    const apps: SplitApp[] = chosen.has(key(p.name))
      ? s.split_apps.filter((a) => key(a.name) !== key(p.name))
      : [...s.split_apps, { name: p.name, path: p.path }];
    vpn.saveSettings({ split_apps: apps, split_mode: mode === 'off' && apps.length ? lastMode : mode });
  }

  async function pick() {
    const app = await vpn.run(() => api.pickExe());
    if (!app) return;
    if (!chosen.has(key(app.name))) {
      vpn.saveSettings({ split_apps: [...s.split_apps, app], split_mode: mode === 'off' ? lastMode : mode });
    }
    loadIcons([app]);
  }

  const hue = (n: string) => [...n].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7);
</script>

<Sheet title="Маршрутизация приложений" subtitle="Раздельное туннелирование по процессам" onclose={() => (vpn.drawer = null)}>
  <div class="master">
    <div><strong>Раздельное туннелирование</strong><small>{enabled ? `Выбрано приложений: ${vpn.splitCount}` : 'Выключено — весь трафик идёт через VPN'}</small></div>
    <Toggle label="Раздельное туннелирование" checked={enabled} onchange={(v) => setMode(v ? lastMode : 'off')} />
  </div>

  <div class="modes" class:dim={!enabled} role="radiogroup" aria-label="Режим">
    <button role="radio" aria-checked={mode === 'bypass'} class:on={mode === 'bypass'} onclick={() => setMode('bypass')}>
      <strong>Исключения</strong><small>Всё через VPN, кроме выбранных. Например, игра идёт напрямую.</small>
    </button>
    <button role="radio" aria-checked={mode === 'only'} class:on={mode === 'only'} onclick={() => setMode('only')}>
      <strong>Только выбранные</strong><small>Через VPN только указанные программы, остальное напрямую.</small>
    </button>
  </div>

  <div class="tools">
    <div class="search"><Icon name="search" size={15} /><input bind:value={q} placeholder="Поиск по процессам" aria-label="Поиск по процессам" spellcheck="false" /></div>
    <button class="ghost" onclick={load} disabled={loading} aria-label="Обновить список" title="Обновить список"><Icon name="refresh" size={16} /></button>
    <button class="ghost wide" onclick={pick}><Icon name="folder" size={16} />Выбрать .exe</button>
  </div>

  <ul class="list">
    {#each rows as p (key(p.name))}
      {@const on = chosen.has(key(p.name))}
      <li class:on>
        <span class="icon">
          {#if p.path && icons[p.path]}<img src={icons[p.path]} alt="" width="26" height="26" />
          {:else}<span class="letter" style:--h={hue(p.name)}>{p.name.charAt(0).toUpperCase()}</span>{/if}
        </span>
        <span class="info"><span class="name">{p.name.replace(/\.exe$/i, '')}</span><span class="proc num">{p.name}</span></span>
        <Toggle label={`Правило для ${p.name}`} checked={on} onchange={() => toggleApp(p)} />
      </li>
    {:else}
      <li class="none">{loading ? 'Загружаю список…' : 'Ничего не найдено'}</li>
    {/each}
  </ul>

  <p class="hint">
    {#if vpn.active}Изменения применяются сразу: соединение перезапустится, kill switch останется включённым.{:else}Правила применятся при следующем подключении.{/if}
  </p>
</Sheet>

<style>
  .master { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 14px; border-radius: 14px; background: var(--panel-2); border: 1px solid var(--line); }
  .master strong { display: block; font-size: 14px; }
  small { color: var(--muted); font-size: 12px; display: block; margin-top: 2px; }
  .modes { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin: 10px 0; transition: opacity 0.3s; }
  .modes.dim { opacity: 0.5; }
  .modes button { text-align: left; padding: 11px 12px; border-radius: 12px; background: var(--panel-2); border: 1px solid var(--line); transition: border-color 0.3s, background 0.3s, transform 0.2s; }
  .modes button:hover { transform: translateY(-1px); }
  .modes button.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--panel-2)); box-shadow: 0 6px 20px rgba(var(--glow), 0.18); }
  .modes strong { font-size: 13.5px; }

  .tools { display: flex; gap: 8px; margin-bottom: 8px; }
  .search { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 12px; border-radius: 10px; background: var(--panel-2); border: 1px solid var(--line); color: var(--muted); }
  .search:focus-within { border-color: var(--accent); }
  .search input { flex: 1; min-width: 0; background: none; border: 0; outline: none; color: var(--text); }
  .ghost { height: 38px; min-width: 38px; padding: 0 10px; border-radius: 10px; display: inline-flex; align-items: center; justify-content: center; gap: 7px; background: var(--panel-2); border: 1px solid var(--line); font-weight: 600; white-space: nowrap; transition: background 0.2s, border-color 0.2s; }
  .ghost:hover:not(:disabled) { background: var(--panel-3); border-color: color-mix(in srgb, var(--accent) 50%, var(--line)); }
  .ghost:disabled { opacity: 0.5; }

  .list { list-style: none; margin: 0; padding: 0 2px 0 0; flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  li { display: flex; align-items: center; gap: 11px; padding: 8px 10px; border-radius: 12px; border: 1px solid transparent; transition: background 0.25s, border-color 0.25s; }
  li:hover { background: var(--panel-2); }
  li.on { background: color-mix(in srgb, var(--accent) 11%, transparent); border-color: color-mix(in srgb, var(--accent) 35%, transparent); }
  .icon { width: 34px; height: 34px; border-radius: 9px; display: grid; place-items: center; background: color-mix(in srgb, var(--bg) 55%, transparent); flex: none; }
  .icon img { image-rendering: auto; }
  .letter { width: 26px; height: 26px; border-radius: 7px; display: grid; place-items: center; font-weight: 700; font-size: 13px; color: #fff; background: hsl(var(--h) 55% 42%); }
  .info { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .name { font-weight: 600; font-size: 13.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .proc { color: var(--muted); font-size: 11.5px; font-family: var(--mono); }
  .none { justify-content: center; color: var(--muted); padding: 24px; }
  .hint { margin: 10px 0 0; color: var(--muted); font-size: 12px; }
</style>
