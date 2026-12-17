<script lang="ts">
  import { vpn } from '$lib/store.svelte';
  import type { Settings } from '$lib/types';
  import ThemePicker from './ThemePicker.svelte';
  import Toggle from './Toggle.svelte';

  const s = $derived(vpn.snap.settings);

  let bypass = $state('');
  $effect(() => {
    bypass = vpn.snap.settings.bypass_domains.join('\n');
  });

  function saveBypass() {
    const list = bypass
      .split(/[\n,]+/)
      .map((x) => x.trim().replace(/^\*?\./, ''))
      .filter(Boolean);
    vpn.saveSettings({ bypass_domains: list });
  }

  function text(key: 'remote_dns' | 'direct_dns', value: string) {
    const v = value.trim();
    if (v && v !== s[key]) vpn.saveSettings({ [key]: v } as Partial<Settings>);
  }
</script>

<div class="wrap">
  <section>
    <h4>Тема оформления</h4>
    <ThemePicker />
  </section>

  <section>
    <h4>Защита</h4>
    <div class="row">
      <div><strong>Kill switch</strong><small>Брандмауэр Windows блокирует весь трафик вне туннеля, даже если ядро упало. Нужны права администратора.</small></div>
      <Toggle label="Kill switch" checked={s.kill_switch} onchange={(v) => vpn.saveSettings({ kill_switch: v })} />
    </div>
    <div class="row">
      <div><strong>Доступ к локальной сети</strong><small>Принтеры, NAS и роутер доступны мимо VPN.</small></div>
      <Toggle label="Локальная сеть" checked={s.lan_bypass} onchange={(v) => vpn.saveSettings({ lan_bypass: v })} />
    </div>
    <div class="row">
      <div><strong>IPv6</strong><small>Выключено — безопаснее: IPv6-трафик не утечёт мимо туннеля.</small></div>
      <Toggle label="IPv6" checked={s.ipv6} onchange={(v) => vpn.saveSettings({ ipv6: v })} />
    </div>
  </section>

  <section>
    <h4>Запуск</h4>
    <div class="row">
      <div><strong>Подключаться при запуске</strong><small>Использует последний выбранный сервер.</small></div>
      <Toggle label="Автоподключение" checked={s.auto_connect} onchange={(v) => vpn.saveSettings({ auto_connect: v })} />
    </div>
    <div class="row">
      <div><strong>Запускать свёрнутым</strong><small>Окно скрыто в трее.</small></div>
      <Toggle label="Свёрнутый запуск" checked={s.start_minimized} onchange={(v) => vpn.saveSettings({ start_minimized: v })} />
    </div>
  </section>

  <section>
    <h4>Сеть</h4>
    <div class="grid">
      <label>DNS через VPN<input value={s.remote_dns} onchange={(e) => text('remote_dns', e.currentTarget.value)} spellcheck="false" /></label>
      <label>DNS напрямую<input value={s.direct_dns} onchange={(e) => text('direct_dns', e.currentTarget.value)} spellcheck="false" /></label>
      <label>
        Режим TUN
        <select value={s.tun_stack} onchange={(e) => vpn.saveSettings({ tun_stack: e.currentTarget.value as Settings['tun_stack'] })}>
          <option value="mixed">mixed (рекомендуется)</option>
          <option value="system">system</option>
          <option value="gvisor">gvisor (совместимость)</option>
        </select>
      </label>
    </div>
    <label class="full">
      Домены напрямую (по одному в строке)
      <textarea rows="3" bind:value={bypass} onblur={saveBypass} placeholder="example.ru" spellcheck="false"></textarea>
    </label>
    <p class="hint">Изменения сети применяются при следующем подключении.</p>
  </section>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 18px; overflow-y: auto; flex: 1; min-height: 0; padding-right: 6px; }
  h4 { margin: 0 0 8px; font-size: 12px; text-transform: uppercase; letter-spacing: 0.08em; color: var(--muted); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 18px; padding: 12px 14px; background: var(--panel-2); border-radius: 12px; margin-bottom: 6px; }
  .row strong { display: block; font-size: 14px; }
  small { color: var(--muted); font-size: 12px; display: block; margin-top: 2px; max-width: 46ch; }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-bottom: 10px; }
  label { display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; color: var(--muted); }
  input, select, textarea { height: 38px; padding: 0 12px; border-radius: 10px; border: 1px solid var(--line); background: var(--panel-2); color: var(--text); outline: none; }
  textarea { height: auto; padding: 10px 12px; resize: vertical; font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace; font-size: 12.5px; }
  input:focus, select:focus, textarea:focus { border-color: var(--accent); }
  .hint { color: var(--muted); font-size: 12px; margin: 8px 0 0; }
</style>
