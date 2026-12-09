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
  ['minecraft', 'Minecraft', '#6fbf3f', 'none', true, 'Multi Link'],
  ['apex', 'Apex Legends', '#ef4444', 'none', true, 'Windows'],
  ['r6', 'Rainbow Six Siege', '#eab308', 'none', false, null],
  ['cod', 'Call of Duty', '#22c55e', 'none', true, 'Windows'],
  ['outlast', 'The Outlast Trials', '#94a3b8', 'none', true, 'Steam'],
].map(([id, name, color, stats, installed, source], i) => ({
  id, name, color, stats, installed, source, running: id === 'wot', enabled: true,
  playtime_total: [412, 0, 188, 96, 230, 61, 96, 0, 40, 12][i] * 3600, playtime_today: id === 'wot' ? 4980 : i === 0 ? 1800 : 0,
}));

const settings: Record<string, unknown> = {
  language: 'de', setup_done: new URLSearchParams(location.search).get('setup') !== '1', autostart: true, close_to_tray: true,
  enabled_games: [], game_paths: {}, launch_options: {}, overlay_mode: {}, overlay_hotkey: 'Ctrl+Shift+O', overlay_edit_hotkey: 'Ctrl+Shift+E',
  overlay_widgets: {}, history_days: 365, bungie_name: 'Guardian#1234', d1_name: '', d1_platform: 2, wot_nickname: 'Tankfahrer',
  wot_region: 'eu', steam_id: '76561198000000000', discord_enabled: true, discord_app_id: '', notify_friend_online: true,
  notify_news: true, notify_in_overlay: true, presentmon_path: '', vrchat_osc: true,
  bungie_client_id: '', destiny_nav: 'column', destiny_nav_pinned: false,
  mc_dir: '', mc_ram_mb: 4096, mc_client_id: '', mc_accounts: [{ uuid: '069a79f444e94726a5befca90e38aaf5', name: 'Steve_42' }], mc_active_account: '069a79f444e94726a5befca90e38aaf5', mc_hide_on_launch: true, mc_launch_via: 'auto', destiny_view: 'columns', destiny_farming: false,
  inventory_hotkey: 'Ctrl+Shift+I', wishlist_urls: ['https://raw.githubusercontent.com/48klocs/dim-wish-list-sources/master/voltron.txt'], destiny_version: 2, hardware_acceleration: true,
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

// ---- Destiny-Beispielinventar ----
const DB = { KIN: 1498876634, ENE: 2465295065, POW: 953998645, HEL: 3448274439, GAU: 3551918588, CHE: 14239492, LEG: 20886954, CLA: 1585787867 };
const AS = [2996146975, 392767087, 1943323491, 1735777505, 144602215, 4244567218];
const chars = [
  { id: 'c1', class_type: 0, light: 2013, emblem: '', emblem_bg: '', last_played: '2026-12-06' },
  { id: 'c2', class_type: 1, light: 2010, emblem: '', emblem_bg: '', last_played: '2026-12-05' },
  { id: 'c3', class_type: 2, light: 2008, emblem: '', emblem_bg: '', last_played: '2026-12-01' },
];
const wNames = ['Fatebringer', 'Ace of Spades', 'Funkenregen', 'Gjallarhorn', 'Zielsucher', 'Erinnerung', 'Vex Mythoclast', 'Seelenfresser'];
const aNames = ['Sonnenhelm', 'Herzschlag-Handschuhe', 'Zentrums-Brustschutz', 'Wanderer-Beinschutz', 'Markierung'];
let seq = 0;
let rs = 11;
const rnd = () => (rs = (rs * 9301 + 49297) % 233280) / 233280;
function ditem(owner: string, bucket: number, equipped: boolean, armor: boolean, cls = 3) {
  seq++;
  const exotic = rnd() > 0.85;
  const name = armor ? aNames[[DB.HEL, DB.GAU, DB.CHE, DB.LEG, DB.CLA].indexOf(bucket)] + (exotic ? ' (Exotic)' : '') : wNames[Math.floor(rnd() * wNames.length)];
  return {
    id: 'i' + seq, instanced: true, hash: armor ? 5000 + seq : 100 + wNames.indexOf(name), name, icon: '', watermark: '',
    tier: exotic ? 6 : 5, item_type: armor ? 2 : 3, sub_type: 0, type_name: armor ? 'Rüstung' : 'Handfeuerwaffe', bucket, owner, equipped,
    postmaster: false, power: 1990 + Math.floor(rnd() * 25), element: armor ? 0 : 1 + Math.floor(rnd() * 4), class_type: armor ? cls : 3,
    locked: rnd() > 0.8, masterwork: rnd() > 0.7, quantity: 1, transferable: true, equippable: true,
    stats: armor ? AS.map((h, k) => ({ hash: h, name: ['Waffen', 'Gesundheit', 'Klasse', 'Granate', 'Super', 'Nahkampf'][k], value: 2 + Math.floor(rnd() * 30) })) : [
      { hash: 1, name: 'Reichweite', value: 62 }, { hash: 2, name: 'Stabilität', value: 71 }, { hash: 3, name: 'Handhabung', value: 55 }],
    perks: armor ? [] : [{ hash: 1, name: 'Lauf mit Kanneluren', icon: '', desc: '', kind: 0, wish: true }, { hash: 2, name: 'Hochkaliber', icon: '', desc: '', kind: 0, wish: false }, { hash: 3, name: 'Leichentuch', icon: '', desc: '', kind: 0, wish: true }, { hash: 4, name: 'Memento Mori', icon: '', desc: '', kind: 0, wish: true }],
    wish: !armor && rnd() > 0.75, objectives: [], collectible: 0,
  };
}
const ditems: any[] = [];
for (const c of chars) {
  for (const b of [DB.KIN, DB.ENE, DB.POW]) for (let n = 0; n < 4 + Math.floor(rnd() * 4); n++) ditems.push(ditem(c.id, b, n === 0, false));
  for (const b of [DB.HEL, DB.GAU, DB.CHE, DB.LEG, DB.CLA]) for (let n = 0; n < 2 + Math.floor(rnd() * 4); n++) ditems.push(ditem(c.id, b, n === 0, true, c.class_type));
}
for (let n = 0; n < 60; n++) ditems.push(ditem('vault', [DB.KIN, DB.ENE, DB.POW][n % 3], false, false));
for (let n = 0; n < 50; n++) ditems.push(ditem('vault', [DB.HEL, DB.GAU, DB.CHE, DB.LEG, DB.CLA][n % 5], false, true, n % 3));
ditems.push({ ...ditem('c1', 1345459588, false, false), item_type: 26, name: 'Besiege 50 Gegner mit Solar', objectives: [{ desc: 'Gegner', progress: 40, total: 50, complete: false }] });
const bucketNames: Record<number, string> = { [DB.KIN]: 'Kinetik', [DB.ENE]: 'Energie', [DB.POW]: 'Power', [DB.HEL]: 'Helm', [DB.GAU]: 'Arme', [DB.CHE]: 'Brust', [DB.LEG]: 'Beine', [DB.CLA]: 'Klassen-Item' };
const dinv = () => ({
  version: 2, membership_type: 3, membership_id: 'm1', characters: chars, items: ditems,
  buckets: Object.entries(bucketNames).map(([h, name], order) => ({ hash: Number(h), name, order })),
  vault_used: 110, vault_max: 700, fetched_at: Math.floor(Date.now() / 1000) - 12,
});
const dloadouts: any[] = [
  { id: 1, version: 2, name: 'PvP – Schmelztiegel', class_type: 0, created: now, items: ditems.filter((i) => i.owner === 'c1' && i.equipped).map((i) => ({ id: i.id, hash: i.hash, equip: true })) },
  { id: 2, version: 2, name: 'Dungeon Solo', class_type: 1, created: now, items: ditems.filter((i) => i.owner === 'c2' && i.equipped).map((i) => ({ id: i.id, hash: i.hash, equip: true })) },
];
function dmove(id: string, target: string, equip: boolean) {
  const it = ditems.find((i) => i.id === id);
  if (it) {
    if (equip) ditems.filter((i) => i.owner === target && i.bucket === it.bucket).forEach((i) => (i.equipped = false));
    it.owner = target;
    it.equipped = equip;
  }
  return dinv();
}

mockWindows('main');
const mcInst = [
  { id: 'atm10', name: 'All the Mods 10', mc_version: '1.21.1', loader: 'neoforge', loader_version: '21.1.77', version_id: 'neoforge-21.1.77', installed: true, ram_mb: 10240, java_args: '', color: '#d9783e', created: now - 864000, last_played: now - 86400, playtime_secs: 23 * 3600, origin: '' },
  { id: 'better-mc', name: 'Better MC [Fabric]', mc_version: '1.21.4', loader: 'fabric', loader_version: '0.16.9', version_id: 'fabric-loader-0.16.9-1.21.4', installed: true, ram_mb: 6144, java_args: '', color: '#6fbf3f', created: now - 600000, last_played: now - 7200, playtime_secs: 61 * 3600, origin: '' },
  { id: 'vanilla', name: 'Vanilla Survival', mc_version: '1.21.4', loader: 'vanilla', loader_version: '', version_id: '1.21.4', installed: true, ram_mb: 4096, java_args: '', color: '#5aa9ff', created: now - 900000, last_played: now - 259200, playtime_secs: 112 * 3600, origin: '' },
];
const mcMods = ['Applied Energistics 2', 'Create', 'JEI', 'Mekanism', 'Sodium', 'Waystones'].map((n, i) => ({ file: n.toLowerCase().replace(/ /g, '-') + (i === 3 ? '.jar.disabled' : '.jar'), name: n.toLowerCase().replace(/ /g, '-'), enabled: i !== 3, size: 1e6 * (i + 1), modified: now - i * 86400, is_dir: false }));
mockIPC((cmd, args: any) => {
  switch (cmd) {
    case 'get_settings': return settings;
    case 'wot_account': return { logged_in: true, account_id: 500123, nickname: 'Tankfahrer_2', region: 'eu', expires_at: now + 12 * 86400, app_id_set: true };
    case 'mc_overview': return { root: 'C:\Users\Du\AppData\Roaming\MultiLink\minecraft', instances: mcInst, accounts: settings.mc_accounts, active: settings.mc_active_account, client_id_set: true, running: ['better-mc'], running_since: { 'better-mc': now - 2520 }, official: true, launch_via: 'multilink' };
    case 'mc_versions': return ['1.21.4', '1.21.3', '1.21.1', '1.20.1', '1.12.2'].map((id) => ({ id, type: 'release', releaseTime: '' }));
    case 'mc_loader_versions': return args.loader === 'neoforge' ? ['21.1.77', '21.1.76'] : ['0.16.9', '0.16.8'];
    case 'mc_content': return args.kind === 'mods' ? mcMods : args.kind === 'saves' ? [{ file: 'Neue Welt', name: 'Neue Welt', enabled: true, size: 0, modified: now - 3600, is_dir: true }] : [];
    case 'mc_log': return ['[18:42:01] [main/INFO]: Loading Minecraft 1.21.1 with NeoForge 21.1.77', '[18:42:05] [main/WARN]: Mod uses deprecated API', '[18:42:09] [main/ERROR]: Incompatible mods found!'];
    case 'mc_search': return { total: 2, notes: [], hits: [
      { source: 'modrinth', id: 'sodium', slug: 'sodium', title: 'Sodium', description: 'A high-performance rendering engine replacement for Minecraft.', icon: '', author: 'jellysquid3', downloads: 261000000, updated: new Date().toISOString(), loaders: ['fabric', 'neoforge'], server: false, url: 'https://modrinth.com/mod/sodium' },
      { source: 'curseforge', id: '238222', slug: 'jei', title: 'Just Enough Items (JEI)', description: 'View Items and Recipes', icon: '', author: 'mezz', downloads: 400000000, updated: new Date().toISOString(), loaders: ['forge', 'neoforge', 'fabric'], server: true, url: 'https://www.curseforge.com/minecraft/mc-mods/jei' },
    ] };
    case 'mc_tracked': return [{ kind: 'mods', file: 'sodium.jar', source: 'modrinth', project_id: 'sodium', version_id: 'x', version_name: '0.6.9', title: 'Sodium', icon: '' }];
    case 'mc_manual_list': return [];
    case 'mc_importable': return [{ source: 'curseforge', name: 'ATM9', path: 'C:/x', mc_version: '1.20.1', loader: 'forge', loader_version: '47.2.0', mods: 400 }];
    case 'srv_list': return [{ id: 'atm10-server', name: 'ATM10-Server', mc_version: '1.21.1', loader: 'neoforge', loader_version: '21.1.77', ram_mb: 10240, port: 25565, installed: true, color: '#d9783e', origin: '', created: now, last_started: now - 3600, auto_start: true, auto_stop_minutes: 10, backup_minutes: 30, backup_keep: 10, upnp: true, status: 'online', players: ['Steve_42', 'Alex_Builds'], since: now - 4000, eula: true }];
    case 'srv_log': return ['[18:42:01] [Server thread/INFO]: Starting minecraft server version 1.21.1', '[18:42:40] [Server thread/INFO]: Done (38.912s)! For help, type "help"', '[18:44:12] [Server thread/INFO]: Steve_42 joined the game'];
    case 'srv_net': return { lan: '192.168.0.24', port: 25565 };
    case 'srv_stats': return { cpu: 34, ram_mb: 6200 };
    case 'srv_properties': return { 'max-players': '8', gamemode: 'survival', difficulty: 'normal', motd: 'ATM10 mit den Kumpels' };
    case 'srv_players': return { online: ['Steve_42', 'Alex_Builds'], ops: ['Steve_42'], whitelist: [], banned: [] };
    case 'srv_worlds': return [{ name: 'world', active: true, size: 3.4e9, modified: now - 600 }];
    case 'srv_backups': return [{ file: '2026-12-08_18-50-00_world_auto.zip', size: 1.2e9, created: now - 600 }];
    case 'mc_create_instance': return { ...mcInst[0], id: 'neu', name: args.name || 'Neu' };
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
    case 'plugin:app|version': return '0.2.0';
    case 'destiny_status': return { auth: { logged_in: new URLSearchParams(location.search).get('login') !== '1', membership_id: '4611686018', missing: [] }, manifest_d2: true, manifest_d1: false, redirect: 'https://deragent100.github.io/multi-link/auth/' };
    case 'destiny_inventory': return dinv();
    case 'destiny_tags': return { i1: { tag: 'favorite', notes: 'PvP-Hauptwaffe' }, i5: { tag: 'junk', notes: '' } };
    case 'destiny_move': return dmove(args.itemId, args.target, args.equip);
    case 'destiny_loadouts': return dloadouts;
    case 'destiny_optimize': {
      const arm = (b: number) => ditems.filter((i) => i.bucket === b && i.item_type === 2 && (i.class_type === args.request.class_type || i.class_type === 3)).slice(0, 2);
      const res = [];
      for (const a of arm(DB.HEL)) for (const b of arm(DB.GAU)) for (const c of arm(DB.CHE)) for (const d of arm(DB.LEG)) for (const e of arm(DB.CLA)) {
        const st = AS.map((h) => [a, b, c, d, e].reduce((x, it) => x + (it.stats.find((s: any) => s.hash === h)?.value ?? 0), 0));
        res.push({ items: [a.id, b.id, c.id, d.id, e.id], stats: st, mods: [0, 1, 0, 0, 0, 0], total: st.reduce((x, y) => x + y, 0) });
      }
      res.sort((x, y) => y.total - x.total);
      return { results: res, checked: 1284, matching: res.length };
    }
    case 'destiny_progress': return {
      season: { name: 'Saison der Schmiede', desc: '', icon: '', level: 87, progress: 72400, total: 100000, step: '' }, weekly_reset: now + 2 * 86400 + 52000,
      characters: chars.map((c) => ({ character: c.id,
        milestones: [{ name: 'Nightfall: 3 Abschlüsse', desc: '', icon: '', level: 0, progress: 2, total: 3, step: '' }, { name: 'Schmelztiegel', desc: '', icon: '', level: 0, progress: 8, total: 8, step: '' }, { name: 'Raid: Wöchentlicher Boss', desc: '', icon: '', level: 0, progress: 0, total: 1, step: '' }],
        ranks: [{ name: 'Vorhut', desc: '', icon: '', level: 14, progress: 45, total: 100, step: 'Mythisch I' }, { name: 'Schmelztiegel', desc: '', icon: '', level: 9, progress: 80, total: 100, step: 'Legende II' }] })),
    };
    case 'destiny_vendors': return ['Zavala', 'Shaxx', 'Drifter', 'Xûr', 'Banshee-44', 'Ada-1'].map((n, k) => ({ hash: k, name: n, subtitle: ['Vorhut', 'Schmelztiegel', 'Gambit', 'Exotisch', 'Waffenschmied', 'Rüstung'][k], icon: '', refresh: new Date(Date.now() + (k + 3) * 3600000).toISOString(),
      sales: Array.from({ length: 6 }, (_, j) => ({ hash: j, name: 'Angebot ' + (j + 1), icon: '', tier: j % 3 === 0 ? 6 : 5, type_name: 'Waffe', costs: [{ name: 'Glanz', icon: '', quantity: [300, 500, 50][j % 3] }], missing: j === 1 })) }));
    default: return null;
  }
}, { shouldMockEvents: true });
