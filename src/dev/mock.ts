/**
 * Nur für die Entwicklung: Simuliert das Rust-Backend, damit die Oberfläche
 * auch im normalen Browser (ohne Tauri) getestet werden kann.
 * Wird in Produktions-Builds nie geladen.
 */
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';

const now = Math.floor(Date.now() / 1000);
const games = [
  ['destiny2', 'Destiny 2', '#38bdf8', 'bungie', true, 'Steam'],
  ['destiny1', 'Destiny', '#7dd3fc', 'bungie_d1', false, null],
  ['wot', 'World of Tanks', '#84cc16', 'wargaming', true, 'Steam'],
  ['warthunder', 'War Thunder', '#f97316', 'warthunder', true, 'Steam'],
  ['vrchat', 'VRChat', '#c084fc', 'vrchat', true, 'Steam'],
  ['apex', 'Apex Legends', '#ef4444', 'none', true, 'Windows'],
  ['r6', 'Rainbow Six Siege', '#eab308', 'none', false, null],
  ['cod', 'Call of Duty', '#22c55e', 'none', true, 'Windows'],
  ['outlast', 'The Outlast Trials', '#94a3b8', 'none', true, 'Steam'],
].map(([id, name, color, stats, installed, source], i) => ({
  id, name, color, stats, installed, source, running: id === 'wot', enabled: true,
  playtime_total: [412, 0, 188, 96, 230, 96, 0, 40, 12][i] * 3600, playtime_today: id === 'wot' ? 4980 : i === 0 ? 1800 : 0,
}));

const settings: Record<string, unknown> = {
  language: 'de', setup_done: new URLSearchParams(location.search).get('setup') !== '1', autostart: true, close_to_tray: true,
  enabled_games: [], game_paths: {}, overlay_mode: {}, overlay_hotkey: 'Ctrl+Shift+O', overlay_edit_hotkey: 'Ctrl+Shift+E',
  overlay_widgets: {}, history_days: 365, bungie_name: 'Guardian#1234', d1_name: '', d1_platform: 2, wot_nickname: 'Tankfahrer',
  wot_region: 'eu', steam_id: '76561198000000000', discord_enabled: true, discord_app_id: '', notify_friend_online: true,
  notify_news: true, notify_in_overlay: true, presentmon_path: '', vrchat_osc: true,
};

const d2 = (ts: number, kd: number) => ({
  game: 'destiny2', ts, player: 'Guardian#1234',
  kpis: [
    { key: 'power', value: '2010' }, { key: 'kd_pvp', value: kd.toFixed(2) }, { key: 'winrate', value: '54.2 %' },
    { key: 'playtime_h', value: '1.204 h' }, { key: 'matches_pvp', value: '2.311' }, { key: 'public_events', value: '845' }, { key: 'raids', value: '87' },
  ],
  series: { kd, winrate: 54.2 },
});
const wot = { game: 'wot', ts: now - 600, player: 'Tankfahrer', kpis: [{ key: 'global_rating', value: '6.874' }, { key: 'winrate', value: '53.21 %' }, { key: 'battles', value: '12.410' }, { key: 'avg_damage', value: '1.640' }], series: { winrate: 53.2 } };
const history = Array.from({ length: 14 }, (_, i) => d2(now - (14 - i) * 86400, 1.2 + Math.sin(i / 2) * 0.1 + i * 0.015));

const news = games.filter((g) => g.id !== 'destiny1').flatMap((g, i) => [0, 1].map((k) => ({
  gid: `${g.id}${k}`, game: g.id, title: k ? `${g.name} – Patchnotes ${3 + i}.${k}` : `${g.name}: Neues Event startet diese Woche`,
  url: 'https://store.steampowered.com/news', date: now - (i * 3 + k * 20) * 3600, feed: 'steam_community_announcements',
  summary: 'Die wichtigsten Änderungen im Überblick: Balance-Anpassungen, Fehlerbehebungen und neue Inhalte.',
})));

mockWindows('main');
mockIPC((cmd, args: any) => {
  switch (cmd) {
    case 'get_settings': return settings;
    case 'save_settings': Object.assign(settings, args.settings); return [];
    case 'secret_status': return { bungie_api_key: true, wargaming_app_id: true, steam_api_key: true };
    case 'list_games': case 'scan_games': return games;
    case 'live_status': return { running: 'wot', since: now - 4980 };
    case 'playtime_days': return [1.5, 0.5, 2.8, 1.2, 3.4, 4.1, 1.4].map((h, i) => ({ date: new Date(Date.now() - (6 - i) * 86400000).toISOString().slice(0, 10), seconds: h * 3600 }));
    case 'get_stats': return args.game === 'destiny2' ? history[history.length - 1] : args.game === 'wot' ? wot : null;
    case 'stats_history': return args.game === 'destiny2' ? history : args.game === 'wot' ? [wot] : [];
    case 'refresh_stats': return args.game === 'destiny2' ? d2(now, 1.42) : args.game === 'wot' ? wot : Promise.reject('NO_STATS');
    case 'get_matches': return Array.from({ length: 8 }, (_, i) => ({ date: new Date(Date.now() - i * 3.6e6).toISOString(), mode: [10, 12, 4, 63, 18][i % 5], win: i % 3 !== 1, kills: 12 + i, deaths: 8 + (i % 4), assists: 3 + i, kd: (12 + i) / (8 + (i % 4)), duration: 640 + i * 30 }));
    case 'get_news': return news.filter((n) => !args.game || n.game === args.game).slice(0, args.limit ?? 30);
    case 'refresh_news': return 2;
    case 'list_friends': return {
      local: [{ id: 1, name: 'Kaiser_92', steamid: '1', note: 'Raids Do/Fr abends', squad: 'Raid-Team' }, { id: 2, name: 'NightOwl', steamid: '2', note: '', squad: 'VR-Crew' }],
      steam: [
        { steamid: '1', name: 'Kaiser_92', avatar: '', online: true, state: 1, game: 'Destiny 2' },
        { steamid: '2', name: 'NightOwl', avatar: '', online: true, state: 1, game: 'VRChat' },
        { steamid: '3', name: 'Tankfahrer_2', avatar: '', online: true, state: 3, game: '' },
        { steamid: '4', name: 'Sniper_Elite', avatar: '', online: false, state: 0, game: '' },
      ],
    };
    case 'vrchat_status': return { active: true, osc_port: 58103, http_port: 52367, last_msg: now, msg_count: 412, avatar: 'avtr_8f3c…', params: { VelocityZ: 0.2, Grounded: true }, vrchat_port: 9000, error: '' };
    case 'data_info': return { path: 'C:\\Users\\…\\AppData\\Roaming\\MultiLink\\multilink.db', size: 1835008 };
    case 'check_update': return null;
    case 'plugin:app|version': return '0.1.0';
    default: return null;
  }
}, { shouldMockEvents: true });
