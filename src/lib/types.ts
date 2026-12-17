export type Phase = 'disconnected' | 'connecting' | 'connected' | 'reconnecting' | 'blocked';
export type Protocol = 'vless' | 'vmess' | 'trojan' | 'shadowsocks' | 'hysteria2';

export interface Server {
  id: string;
  name: string;
  protocol: Protocol;
  host: string;
  port: number;
  transport: string;
  sub_id: string | null;
}

export interface Subscription {
  id: string;
  name: string;
  url: string;
  updated_at: number | null;
  used: number | null;
  total: number | null;
  expire: number | null;
}

export type SplitMode = 'off' | 'bypass' | 'only';
export type ThemeId = 'emerald' | 'glass' | 'starlight' | 'crimson';

export interface SplitApp {
  name: string;
  path: string | null;
}

export interface ProcessEntry {
  name: string;
  path: string | null;
}

export interface Settings {
  kill_switch: boolean;
  lan_bypass: boolean;
  ipv6: boolean;
  tun_stack: 'mixed' | 'system' | 'gvisor';
  remote_dns: string;
  direct_dns: string;
  auto_connect: boolean;
  start_minimized: boolean;
  bypass_domains: string[];
  split_mode: SplitMode;
  split_apps: SplitApp[];
  theme: ThemeId;
}

export interface Snapshot {
  phase: Phase;
  error: string | null;
  connectedAt: number | null;
  servers: Server[];
  subscriptions: Subscription[];
  selected: string | null;
  settings: Settings;
  killswitchEngaged: boolean;
  corePresent: boolean;
  isWindows: boolean;
}

export interface Traffic {
  uploadTotal: number;
  downloadTotal: number;
  uptimeSecs: number;
}

export interface ImportReport {
  added: number;
  skipped: string[];
  subscription: string | null;
}
