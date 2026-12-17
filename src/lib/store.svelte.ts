import { api } from './api';
import type { Settings, Snapshot, ThemeId, Traffic } from './types';

const EMPTY: Snapshot = {
  phase: 'disconnected',
  error: null,
  connectedAt: null,
  servers: [],
  subscriptions: [],
  selected: null,
  settings: {
    kill_switch: true,
    lan_bypass: true,
    ipv6: false,
    tun_stack: 'mixed',
    remote_dns: '1.1.1.1',
    direct_dns: '1.1.1.1',
    auto_connect: false,
    start_minimized: false,
    bypass_domains: [],
    split_mode: 'off',
    split_apps: [],
    theme: 'emerald'
  },
  killswitchEngaged: false,
  corePresent: true,
  isWindows: true
};

export type Nav = 'servers' | 'subscriptions' | 'logs';
export type Drawer = 'split' | 'settings' | null;
export type ProtoFilter = 'all' | 'vless' | 'trojan' | 'hysteria2' | 'other';
export const HISTORY = 60;

export function applyTheme(id: string) {
  if (typeof document === 'undefined') return;
  document.documentElement.dataset.theme = id;
  try {
    localStorage.setItem('aegis-theme', id);
  } catch {
    /* хранилище может быть недоступно */
  }
}

class VpnStore {
  snap = $state<Snapshot>(EMPTY);
  traffic = $state<Traffic | null>(null);
  speed = $state({ up: 0, down: 0 });
  histDown = $state<number[]>(Array(HISTORY).fill(0));
  histUp = $state<number[]>(Array(HISTORY).fill(0));
  latency = $state<number | null>(null);
  pings = $state<Record<string, number | null>>({});
  pinging = $state(false);
  logs = $state<string[]>([]);
  nav = $state<Nav>('servers');
  drawer = $state<Drawer>(null);
  themeOpen = $state(false);
  filter = $state<ProtoFilter>('all');
  query = $state('');
  busy = $state(false);
  toast = $state<{ text: string; kind: 'ok' | 'err' } | null>(null);
  importOpen = $state(false);

  selectedServer = $derived(this.snap.servers.find((s) => s.id === this.snap.selected) ?? null);
  active = $derived(this.snap.phase === 'connected' || this.snap.phase === 'connecting' || this.snap.phase === 'reconnecting');

  filtered = $derived.by(() => {
    const q = this.query.trim().toLowerCase();
    return this.snap.servers.filter((s) => {
      const known = s.protocol === 'vless' || s.protocol === 'trojan' || s.protocol === 'hysteria2';
      const okProto = this.filter === 'all' || (this.filter === 'other' ? !known : s.protocol === this.filter);
      return okProto && (!q || `${s.name} ${s.host} ${s.protocol}`.toLowerCase().includes(q));
    });
  });
  hasOther = $derived(this.snap.servers.some((s) => !['vless', 'trojan', 'hysteria2'].includes(s.protocol)));
  splitCount = $derived(this.snap.settings.split_apps.length);

  #tick = 0;
  #toastTimer: ReturnType<typeof setTimeout> | undefined;
  #last: { up: number; down: number; at: number } | null = null;
  #started = false;

  async init() {
    if (this.#started) return;
    this.#started = true;
    this.snap = await api.getSnapshot();
    this.logs = await api.getLogs();
    await api.onSnapshot((s) => (this.snap = s));
    await api.onLog((line) => {
      this.logs.push(line);
      if (this.logs.length > 400) this.logs.shift();
    });
    setInterval(() => this.#pollTraffic(), 1000);
  }

  async #pollTraffic() {
    if (this.snap.phase !== 'connected') {
      this.traffic = null;
      this.#last = null;
      this.speed = { up: 0, down: 0 };
      this.latency = null;
      return;
    }
    if (this.#tick++ % 5 === 0) api.getLatency().then((ms) => (this.latency = ms)).catch(() => {});
    try {
      const t = await api.getTraffic();
      this.traffic = t;
      if (!t) return;
      const now = performance.now();
      if (this.#last) {
        const dt = (now - this.#last.at) / 1000;
        if (dt > 0) {
          this.speed = {
            up: Math.max(0, (t.uploadTotal - this.#last.up) / dt),
            down: Math.max(0, (t.downloadTotal - this.#last.down) / dt)
          };
          this.histDown = [...this.histDown.slice(1), this.speed.down];
          this.histUp = [...this.histUp.slice(1), this.speed.up];
        }
      }
      this.#last = { up: t.uploadTotal, down: t.downloadTotal, at: now };
    } catch {
      /* ядро ещё поднимается */
    }
  }

  notify(text: string, kind: 'ok' | 'err' = 'ok') {
    this.toast = { text, kind };
    clearTimeout(this.#toastTimer);
    this.#toastTimer = setTimeout(() => (this.toast = null), kind === 'err' ? 6000 : 3000);
  }

  async run<T>(fn: () => Promise<T>): Promise<T | undefined> {
    try {
      return await fn();
    } catch (e) {
      this.notify(String(e), 'err');
    }
  }

  async toggle() {
    if (this.busy) return;
    this.busy = true;
    try {
      if (this.snap.phase === 'disconnected' || this.snap.phase === 'blocked') await api.connect();
      else await api.disconnect();
    } catch (e) {
      this.notify(String(e), 'err');
    } finally {
      this.busy = false;
    }
  }

  async select(id: string) {
    if (id === this.snap.selected) return;
    await this.run(() => api.selectServer(id));
  }

  async saveSettings(patch: Partial<Settings>) {
    await this.run(() => api.updateSettings({ ...this.snap.settings, ...patch }));
  }

  /** Быстрый сервер: самый отзывчивый по TCP-пингу (при необходимости сначала измеряем). */
  async quick() {
    if (this.busy || this.active || this.snap.servers.length === 0) return;
    if (Object.keys(this.pings).length === 0) await this.measure();
    const ranked = this.snap.servers
      .filter((s) => typeof this.pings[s.id] === 'number')
      .sort((a, b) => (this.pings[a.id] as number) - (this.pings[b.id] as number));
    const target = ranked[0] ?? this.snap.servers[0];
    await this.run(() => api.selectServer(target.id));
    await this.toggle();
  }

  recover() {
    return this.run(() => api.recoverInternet());
  }

  setTheme(id: ThemeId) {
    applyTheme(id);
    return this.saveSettings({ theme: id });
  }

  async measure() {
    if (this.pinging) return;
    this.pinging = true;
    try {
      this.pings = (await this.run(() => api.pingServers())) ?? this.pings;
    } finally {
      this.pinging = false;
    }
  }
}

export const vpn = new VpnStore();
