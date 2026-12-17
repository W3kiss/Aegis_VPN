<script lang="ts">
  import { vpn } from '$lib/store.svelte';
  import { formatBytes, formatDuration, formatSpeed } from '$lib/format';
  import { HISTORY } from '$lib/store.svelte';
  import Icon from './Icon.svelte';

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  const phase = $derived(vpn.snap.phase);
  const server = $derived(vpn.selectedServer);
  const uptime = $derived(vpn.snap.connectedAt ? now / 1000 - vpn.snap.connectedAt : 0);

  const label = $derived(
    { disconnected: 'Не защищено', connecting: 'Подключаюсь…', connected: 'Защищено', reconnecting: 'Переподключаюсь…', blocked: 'Интернет заблокирован' }[phase]
  );
  const tone = $derived(
    { disconnected: 'bad', connecting: 'accent', connected: 'ok', reconnecting: 'warn', blocked: 'bad' }[phase]
  );

  const ping = $derived(phase === 'connected' ? vpn.latency : server ? (vpn.pings[server.id] ?? null) : null);
  const proto = $derived.by(() => {
    if (!server) return '—';
    const sec = server.transport.split(' · ')[0];
    const name = { vless: 'VLESS', vmess: 'VMess', trojan: 'Trojan', shadowsocks: 'Shadowsocks', hysteria2: 'Hysteria2' }[server.protocol];
    return sec === 'reality' || sec === 'tls' ? `${name} ${sec === 'reality' ? 'Reality' : 'TLS'}` : name;
  });

  // график: общий масштаб по максимуму, «красивый» потолок
  const peak = $derived(Math.max(1024, ...vpn.histDown, ...vpn.histUp));
  const ceil = $derived.by(() => {
    const steps = [2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 50000, 100000].map((k) => k * 1024);
    return steps.find((s) => s >= peak) ?? peak;
  });
  const W = 300;
  const H = 76;
  const line = (h: number[]) => h.map((v, i) => `${((i / (HISTORY - 1)) * W).toFixed(1)},${(H - (v / ceil) * (H - 4) - 2).toFixed(1)}`).join(' ');
  const down = $derived(line(vpn.histDown));
  const up = $derived(line(vpn.histUp));
  const tick = (f: number) => `${Math.round((ceil * f) / 1024)}`;
</script>

<section class="tele surface">
  <div class="left">
    <div class="status" data-tone={tone}>
      <span class="shield"><Icon name={phase === 'connected' ? 'shield-check' : phase === 'blocked' ? 'lock' : 'shield'} size={16} /></span>
      <strong>{label}</strong>
      {#if phase === 'connected'}<span class="sep">·</span><span class="timer num">{formatDuration(uptime)}</span>{/if}
    </div>
    <dl class="metrics">
      <div><dt>IP сервера</dt><dd class="num mono">{server?.host ?? '—'}</dd></div>
      <div><dt>Пинг</dt><dd class="num">{ping == null ? '—' : `${ping} мс`}</dd></div>
      <div><dt>Протокол</dt><dd>{proto}</dd></div>
      <div>
        <dt>Всего трафика</dt>
        <dd class="num">
          {#if vpn.traffic}↓ {formatBytes(vpn.traffic.downloadTotal)} <span class="dim">↑ {formatBytes(vpn.traffic.uploadTotal)}</span>{:else}—{/if}
        </dd>
      </div>
    </dl>
  </div>

  <div class="chart">
    <div class="ch-head">
      <span>Скорость, КБ/с</span>
      <span class="legend num"><i class="d"></i>{formatSpeed(vpn.speed.down)}<i class="u"></i>{formatSpeed(vpn.speed.up)}</span>
    </div>
    <div class="plot">
      <div class="ticks num"><span>{tick(1)}</span><span>{tick(0.5)}</span><span>0</span></div>
      <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" role="img" aria-label="График скорости трафика">
        <defs>
          <linearGradient id="areaDown" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="var(--accent)" stop-opacity="0.45" />
            <stop offset="1" stop-color="var(--accent)" stop-opacity="0" />
          </linearGradient>
        </defs>
        <line x1="0" x2={W} y1={H / 2} y2={H / 2} class="grid" />
        <line x1="0" x2={W} y1={H - 1} y2={H - 1} class="grid" />
        <polygon points="0,{H} {down} {W},{H}" fill="url(#areaDown)" />
        <polyline points={down} class="l-down" vector-effect="non-scaling-stroke" />
        <polyline points={up} class="l-up" vector-effect="non-scaling-stroke" />
      </svg>
    </div>
  </div>
</section>

<style>
  .tele {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(190px, 1fr);
    gap: 18px;
    padding: 14px 18px;
  }
  .left { min-width: 0; display: flex; flex-direction: column; gap: 12px; }
  .status { display: flex; align-items: center; gap: 8px; --t: var(--accent-2); }
  .status[data-tone='ok'] { --t: var(--ok); }
  .status[data-tone='bad'] { --t: var(--bad); }
  .status[data-tone='warn'] { --t: var(--warn); }
  .shield { color: var(--t); display: grid; transition: color 0.3s; }
  .status strong { color: var(--t); font-size: 14px; transition: color 0.3s; }
  .sep, .timer { color: var(--muted); }
  .timer { color: var(--text); font-weight: 600; }

  .metrics { margin: 0; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px 18px; }
  .metrics div { min-width: 0; }
  dt { color: var(--muted); font-size: 11.5px; margin-bottom: 2px; }
  dd { margin: 0; font-weight: 600; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .mono { font-family: var(--mono); font-size: 13px; }
  .dim { color: var(--muted); font-weight: 500; margin-left: 6px; }

  .chart { min-width: 0; display: flex; flex-direction: column; gap: 6px; }
  .ch-head { display: flex; justify-content: space-between; align-items: center; color: var(--muted); font-size: 11.5px; gap: 8px; }
  .legend { display: inline-flex; align-items: center; gap: 6px; color: var(--text); font-weight: 600; white-space: nowrap; }
  .legend i { width: 8px; height: 8px; border-radius: 50%; display: inline-block; }
  .legend .d { background: var(--accent); }
  .legend .u { background: var(--up); margin-left: 8px; }
  .plot { display: grid; grid-template-columns: auto 1fr; gap: 8px; flex: 1; min-height: 64px; }
  .ticks { display: flex; flex-direction: column; justify-content: space-between; color: var(--muted); font-size: 10.5px; text-align: right; }
  svg { width: 100%; height: 100%; display: block; overflow: visible; }
  .grid { stroke: var(--line); stroke-width: 1; stroke-dasharray: 3 4; }
  .l-down { fill: none; stroke: var(--accent); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .l-up { fill: none; stroke: var(--up); stroke-width: 1.6; stroke-linejoin: round; stroke-linecap: round; opacity: 0.9; }

  @media (max-width: 760px) {
    .tele { grid-template-columns: 1fr; gap: 10px; padding: 12px 14px; }
    .plot { min-height: 56px; }
  }
  @media (max-height: 640px) {
    .tele { padding: 10px 14px; }
    .metrics { gap: 6px 14px; }
  }
</style>
