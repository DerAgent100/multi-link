import { invoke } from '@tauri-apps/api/core';

export interface WidgetPos { x: number; y: number; visible: boolean }

export interface Settings {
  language: 'de' | 'en';
  setup_done: boolean;
  autostart: boolean;
  close_to_tray: boolean;
  enabled_games: string[];
  game_paths: Record<string, string>;
  launch_options: Record<string, string>;
  overlay_mode: Record<string, 'auto' | 'hotkey' | 'off'>;
  overlay_hotkey: string;
  overlay_edit_hotkey: string;
  overlay_widgets: Record<string, WidgetPos>;
  history_days: number;
  bungie_name: string;
  d1_name: string;
  d1_platform: number;
  wot_nickname: string;
  wot_region: string;
  wot_account_id: number;
  wot_token_expires: number;
  steam_id: string;
  discord_enabled: boolean;
  discord_app_id: string;
  notify_friend_online: boolean;
  notify_news: boolean;
  notify_in_overlay: boolean;
  presentmon_path: string;
  vrchat_osc: boolean;
  bungie_client_id: string;
  destiny_nav: 'column' | 'flyout';
  destiny_nav_pinned: boolean;
  mc_dir: string;
  mc_ram_mb: number;
  mc_client_id: string;
  mc_accounts: { uuid: string; name: string }[];
  mc_active_account: string;
  mc_hide_on_launch: boolean;
  mc_launch_via: 'auto' | 'official' | 'multilink';
  destiny_view: 'columns' | 'buckets';
  destiny_farming: boolean;
  inventory_hotkey: string;
  wishlist_urls: string[];
  destiny_version: number;
  hardware_acceleration: boolean;
}

export interface GameInfo {
  id: string;
  name: string;
  color: string;
  installed: boolean;
  source: string | null;
  launch_kind?: 'steam' | 'url' | 'exe' | 'dir' | null;
  running: boolean;
  enabled: boolean;
  stats: 'bungie' | 'bungie_d1' | 'wargaming' | 'warthunder' | 'vrchat' | 'none';
  playtime_total: number;
  playtime_today: number;
}

export interface Kpi { key: string; value: string }
export interface Stats { game: string; ts: number; player: string; kpis: Kpi[]; series: Record<string, number> }
export interface Live { running: string | null; since: number }
export interface DayPlay { date: string; seconds: number }
export interface NewsItem { gid: string; game: string; title: string; url: string; date: number; feed: string; summary: string }
export interface Friend { id: number; name: string; steamid: string; note: string; squad: string }
export interface SteamFriend { steamid: string; name: string; avatar: string; online: boolean; state: number; game: string }
export interface Match { date: string; mode: number; win: boolean; kills: number; deaths: number; assists: number; kd: number; duration: number }
export interface VrcInfo {
  active: boolean; osc_port: number; http_port: number; last_msg: number; msg_count: number;
  avatar: string; params: Record<string, unknown>; vrchat_port: number | null; error: string;
}
export interface SysStats { cpu: number; gpu: number | null; ram_used_gb: number; ram_total_gb: number; fps: number | null }
export interface WtLive { valid: boolean; vehicle: string; speed_kmh: number | null; altitude_m: number | null; throttle: number | null }

export const SECRET_NAMES = ['bungie_api_key', 'wargaming_app_id', 'steam_api_key', 'bungie_client_secret', 'curseforge_api_key'] as const;
export type SecretName = (typeof SECRET_NAMES)[number];

export const api = {
  getSettings: () => invoke<Settings>('get_settings'),
  saveSettings: (settings: Settings) => invoke<string[]>('save_settings', { settings }),
  setSecret: (name: SecretName, value: string) => invoke<void>('set_secret', { name, value }),
  secretStatus: () => invoke<Record<SecretName, boolean>>('secret_status'),

  listGames: () => invoke<GameInfo[]>('list_games'),
  scanGames: () => invoke<GameInfo[]>('scan_games'),
  launchGame: (id: string) => invoke<void>('launch_game', { id }),
  liveStatus: () => invoke<Live>('live_status'),
  playtimeDays: (days: number) => invoke<DayPlay[]>('playtime_days', { days }),

  getStats: (game: string) => invoke<Stats | null>('get_stats', { game }),
  statsHistory: (game: string) => invoke<Stats[]>('stats_history', { game }),
  refreshStats: (game: string) => invoke<Stats>('refresh_stats', { game }),
  getMatches: (game: string) => invoke<Match[]>('get_matches', { game }),

  getNews: (game: string | null, limit = 30) => invoke<NewsItem[]>('get_news', { game, limit }),
  refreshNews: () => invoke<number>('refresh_news'),
  openUrl: (url: string) => invoke<void>('open_url', { url }),
  openToolWindow: (url: string, title: string) => invoke<void>('open_tool_window', { url, title }),
  wotAccount: () => invoke<WotAccount>('wot_account'),
  wotLogin: (region: string) => invoke<WotAccount>('wot_login', { region }),
  wotLogout: () => invoke<WotAccount>('wot_logout'),

  listFriends: () => invoke<{ local: Friend[]; steam: SteamFriend[] }>('list_friends'),
  saveFriend: (friend: Friend) => invoke<number>('save_friend', { friend }),
  deleteFriend: (id: number) => invoke<void>('delete_friend', { id }),
  refreshSteamFriends: () => invoke<SteamFriend[]>('refresh_steam_friends'),

  overlayToggle: () => invoke<void>('overlay_toggle'),
  overlaySetEdit: (on: boolean) => invoke<void>('overlay_set_edit', { on }),
  saveWidget: (id: string, pos: WidgetPos) => invoke<void>('save_widget', { id, pos }),

  vrchatStatus: () => invoke<VrcInfo>('vrchat_status'),
  vrchatChatbox: (text: string) => invoke<void>('vrchat_chatbox', { text }),

  dataInfo: () => invoke<{ path: string; size: number }>('data_info'),
  cleanupNow: () => invoke<void>('cleanup_now'),
  checkUpdate: () => invoke<string | null>('check_update'),
  installUpdate: () => invoke<void>('install_update'),
  restartApp: () => invoke<void>('restart_app'),
};

/** Sekunden -> "2 h 14 min" */
export function fmtDuration(sec: number): string {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  if (h === 0) return `${m} min`;
  return `${h} h ${m.toString().padStart(2, '0')} min`;
}

export function fmtHours(sec: number): string {
  return `${Math.round(sec / 3600).toLocaleString('de-DE')} h`;
}

export interface WotAccount { logged_in: boolean; account_id: number; nickname: string; region: string; expires_at: number; app_id_set: boolean }
