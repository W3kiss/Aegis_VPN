import type { ImportReport, ProcessEntry, Settings, Snapshot, SplitApp, Traffic } from './types';

export const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

/** Для разработки интерфейса в обычном браузере (без Tauri). */
const mock = {
  snap: {
    phase: 'disconnected',
    error: null,
    connectedAt: null,
    selected: 'a1',
    killswitchEngaged: false,
    corePresent: true,
    isWindows: true,
    settings: {
      kill_switch: true,
      lan_bypass: true,
      ipv6: false,
      tun_stack: 'mixed',
      remote_dns: '1.1.1.1',
      direct_dns: '1.1.1.1',
      auto_connect: false,
      start_minimized: false,
      bypass_domains: ['example.ru'],
      split_mode: 'bypass',
      split_apps: [{ name: 'cs2.exe', path: 'C:\\Games\\Steam\\cs2.exe' }],
      theme: 'emerald'
    },
    subscriptions: [
      { id: 's1', name: 'Aegis · личный', url: 'https://example.com/sub/xxxx', updated_at: 1765800000, used: 12_400_000_000, total: 107_374_182_400, expire: 1790000000 }
    ],
    servers: [
      { id: 'a1', name: '🇩🇪 Frankfurt', protocol: 'vless', host: '203.0.113.7', port: 443, transport: 'reality · tcp', sub_id: 's1' },
      { id: 'a2', name: '🇳🇱 Amsterdam', protocol: 'vless', host: '203.0.113.8', port: 443, transport: 'reality · tcp', sub_id: 's1' },
      { id: 'a3', name: '🇫🇮 Helsinki', protocol: 'trojan', host: 'fi.example.com', port: 443, transport: 'tls · ws', sub_id: null },
      { id: 'a4', name: '🇺🇸 New York', protocol: 'hysteria2', host: 'us.example.com', port: 8443, transport: 'quic', sub_id: null },
      { id: 'a5', name: '🇯🇵 Tokyo', protocol: 'vless', host: '203.0.113.50', port: 443, transport: 'reality · tcp', sub_id: 's1' },
      { id: 'a6', name: '🇸🇪 Stockholm', protocol: 'trojan', host: 'se.example.com', port: 443, transport: 'tls · tcp', sub_id: null }
    ]
  } as Snapshot,
  timer: 0 as unknown as ReturnType<typeof setTimeout>
};

type Listener = (s: Snapshot) => void;
const listeners = new Set<Listener>();
function mockEmit() {
  for (const l of listeners) l({ ...mock.snap });
}

export const api = {
  getSnapshot: () => (inTauri ? call<Snapshot>('get_snapshot') : Promise.resolve({ ...mock.snap })),
  getLogs: () => (inTauri ? call<string[]>('get_logs') : Promise.resolve(['INFO inbound/tun[tun-in]: started', 'INFO sing-box started (0.42s)'])),

  async connect() {
    if (inTauri) return call<void>('connect');
    mock.snap.phase = 'connecting';
    mockEmit();
    mock.timer = setTimeout(() => {
      mock.snap.phase = 'connected';
      mock.snap.connectedAt = Math.floor(Date.now() / 1000);
      mock.snap.killswitchEngaged = mock.snap.settings.kill_switch;
      mockEmit();
    }, 1400);
  },
  async disconnect() {
    if (inTauri) return call<void>('disconnect');
    clearTimeout(mock.timer);
    mock.snap.phase = 'disconnected';
    mock.snap.connectedAt = null;
    mock.snap.killswitchEngaged = false;
    mockEmit();
  },
  async recoverInternet() {
    if (inTauri) return call<void>('recover_internet');
    mock.snap.killswitchEngaged = false;
    mockEmit();
  },
  async selectServer(id: string) {
    if (inTauri) return call<void>('select_server', { id });
    mock.snap.selected = id;
    mockEmit();
  },
  async removeServer(id: string) {
    if (inTauri) return call<void>('remove_server', { id });
    mock.snap.servers = mock.snap.servers.filter((s) => s.id !== id);
    mockEmit();
  },
  async removeSubscription(id: string) {
    if (inTauri) return call<void>('remove_subscription', { id });
    mock.snap.subscriptions = mock.snap.subscriptions.filter((s) => s.id !== id);
    mock.snap.servers = mock.snap.servers.filter((s) => s.sub_id !== id);
    mockEmit();
  },
  async updateSettings(settings: Settings) {
    if (inTauri) return call<void>('update_settings', { settings });
    mock.snap.settings = settings;
    mockEmit();
  },
  async importText(text: string): Promise<ImportReport> {
    if (inTauri) return call<ImportReport>('import_text', { text });
    if (!text.trim().startsWith('vless://') && !text.trim().startsWith('http')) throw 'Не похоже на ссылку прокси';
    return { added: 1, skipped: [], subscription: null };
  },
  async refreshSubscription(id: string): Promise<ImportReport> {
    if (inTauri) return call<ImportReport>('refresh_subscription', { id });
    return { added: mock.snap.servers.length, skipped: [], subscription: 'mock' };
  },
  async getLatency(): Promise<number | null> {
    if (inTauri) return call<number | null>('get_latency');
    return mock.snap.phase === 'connected' ? 36 + Math.round(Math.random() * 6) : null;
  },
  async listProcesses(): Promise<ProcessEntry[]> {
    if (inTauri) return call<ProcessEntry[]>('list_processes');
    return [
      { name: 'chrome.exe', path: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe' },
      { name: 'cs2.exe', path: 'C:\\Games\\Steam\\cs2.exe' },
      { name: 'discord.exe', path: 'C:\\Users\\you\\AppData\\Local\\Discord\\discord.exe' },
      { name: 'Telegram.exe', path: 'C:\\Users\\you\\AppData\\Roaming\\Telegram Desktop\\Telegram.exe' },
      { name: 'Spotify.exe', path: 'C:\\Users\\you\\AppData\\Roaming\\Spotify\\Spotify.exe' },
      { name: 'steam.exe', path: 'C:\\Program Files (x86)\\Steam\\steam.exe' },
      { name: 'Code.exe', path: 'C:\\Users\\you\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe' }
    ];
  },
  async getAppIcons(paths: string[]): Promise<Record<string, string>> {
    if (inTauri) return call<Record<string, string>>('get_app_icons', { paths });
    return {};
  },
  async pickExe(): Promise<SplitApp | null> {
    if (inTauri) return call<SplitApp | null>('pick_exe');
    return { name: 'game.exe', path: 'D:\\Games\\game.exe' };
  },
  async getTraffic(): Promise<Traffic | null> {
    if (inTauri) return call<Traffic | null>('get_traffic');
    if (mock.snap.phase !== 'connected') return null;
    const t = Date.now() / 1000;
    return { uploadTotal: Math.floor(t % 1e5) * 800, downloadTotal: Math.floor(t % 1e5) * 9000, uptimeSecs: Math.floor(t - (mock.snap.connectedAt ?? t)) };
  },
  async pingServers(): Promise<Record<string, number | null>> {
    if (inTauri) return call<Record<string, number | null>>('ping_servers');
    return { a1: 38, a2: 41, a3: 62, a4: null };
  },

  async onSnapshot(cb: Listener): Promise<() => void> {
    if (!inTauri) {
      listeners.add(cb);
      return () => listeners.delete(cb);
    }
    const { listen } = await import('@tauri-apps/api/event');
    return listen<Snapshot>('vpn://snapshot', (e) => cb(e.payload));
  },
  async onLog(cb: (line: string) => void): Promise<() => void> {
    if (!inTauri) return () => {};
    const { listen } = await import('@tauri-apps/api/event');
    return listen<string>('vpn://log', (e) => cb(e.payload));
  }
};

export async function windowAction(action: 'minimize' | 'toggleMaximize' | 'hide') {
  if (!inTauri) return;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  const w = getCurrentWindow();
  if (action === 'minimize') await w.minimize();
  else if (action === 'toggleMaximize') await w.toggleMaximize();
  else await w.hide();
}
