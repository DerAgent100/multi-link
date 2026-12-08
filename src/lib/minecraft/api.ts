import { invoke } from '@tauri-apps/api/core';

export type Loader = 'vanilla' | 'fabric' | 'quilt' | 'forge' | 'neoforge';
export const LOADERS: Loader[] = ['vanilla', 'fabric', 'quilt', 'forge', 'neoforge'];
export const LOADER_NAMES: Record<string, string> = {
  vanilla: 'Vanilla', fabric: 'Fabric', quilt: 'Quilt', forge: 'Forge', neoforge: 'NeoForge',
};

export interface Instance {
  id: string;
  name: string;
  mc_version: string;
  loader: Loader;
  loader_version: string;
  version_id: string;
  installed: boolean;
  ram_mb: number;
  java_args: string;
  color: string;
  created: number;
  last_played: number;
  playtime_secs: number;
  origin: string;
}

export interface McAccount { uuid: string; name: string }

export interface Overview {
  root: string;
  instances: Instance[];
  accounts: McAccount[];
  active: string;
  client_id_set: boolean;
  running: string[];
  running_since: Record<string, number>;
  official: boolean;
  launch_via: 'official' | 'multilink';
}

export interface VersionEntry { id: string; type: string; releaseTime: string }

export interface ContentFile {
  file: string;
  name: string;
  enabled: boolean;
  size: number;
  modified: number;
  is_dir: boolean;
  title: string;
  icon: string;
  source: string;
  version: string;
}

export interface DeviceCode { user_code: string; verification_uri: string; expires_in: number }

export interface Progress { id: string; stage: string; done: number; total: number; message: string }

export interface Crash { kind: string; detail: string; mod_id: string | null; action: string; missing: string[] }
export interface DepReport { installed: string[]; not_found: string[]; manual: Manual[] }

export type ContentKind = 'mods' | 'resourcepacks' | 'shaderpacks' | 'saves';

export const mcapi = {
  overview: () => invoke<Overview>('mc_overview'),
  versions: (snapshots: boolean) => invoke<VersionEntry[]>('mc_versions', { snapshots }),
  loaderVersions: (loader: string, mc: string) => invoke<string[]>('mc_loader_versions', { loader, mc }),
  create: (name: string, mcVersion: string, loader: string, loaderVersion: string) =>
    invoke<Instance>('mc_create_instance', { name, mcVersion, loader, loaderVersion }),
  install: (id: string) => invoke<void>('mc_install', { id }),
  update: (id: string, patch: Partial<Pick<Instance, 'name' | 'ram_mb' | 'java_args' | 'color'>>) =>
    invoke<Instance>('mc_update_instance', { id, patch }),
  remove: (id: string) => invoke<void>('mc_delete_instance', { id }),
  content: (target: string, kind: ContentKind) => invoke<ContentFile[]>('mc_content', { target, kind }),
  toggle: (target: string, kind: ContentKind, file: string, enabled: boolean) =>
    invoke<string>('mc_toggle_content', { target, kind, file, enabled }),
  search: (query: Query) => invoke<SearchResult>('mc_search', { query }),
  tracked: (target: string) => invoke<Tracked[]>('mc_tracked', { target }),
  installContent: (target: string, source: string, project: string, kind: string) =>
    invoke<InstallResult>('mc_install_content', { target, source, project, kind }),
  checkUpdates: (target: string) => invoke<Update[]>('mc_check_updates', { target }),
  applyUpdates: (target: string, files: string[]) => invoke<UpdateResult>('mc_apply_updates', { target, files }),
  removeContent: (target: string, kind: string, file: string) => invoke<void>('mc_remove_content', { target, kind, file }),
  installModpack: (source: string, project: string, version = '') => invoke<{ instance: Instance; manual: Manual[] }>('mc_install_modpack', { source, project, version }),
  manualList: (id: string) => invoke<Manual[]>('mc_manual_list', { id }),
  importable: () => invoke<Importable[]>('mc_importable'),
  importInstance: (path: string) => invoke<Instance>('mc_import', { path }),
  fetchMissing: (target: string, extra: string[] = []) => invoke<DepReport>('mc_fetch_missing', { target, extra }),
  openFolder: (id: string, sub = '') => invoke<void>('mc_open_folder', { id, sub }),
  launch: (id: string, account = '') => invoke<void>('mc_launch', { id, account }),
  kill: (id: string) => invoke<void>('mc_kill', { id }),
  cancelWait: (id: string) => invoke<void>('mc_cancel_wait', { id }),
  log: (id: string) => invoke<string[]>('mc_log', { id }),
  openLogWindow: (id: string) => invoke<void>('mc_open_log_window', { id }),
  showInApp: (id: string) => invoke<void>('mc_show_in_app', { id }),
  uploadLog: (id: string) => invoke<string>('mc_upload_log', { id }),
  loginStart: () => invoke<DeviceCode>('mc_login_start'),
  loginCancel: () => invoke<void>('mc_login_cancel'),
  removeAccount: (uuid: string) => invoke<void>('mc_remove_account', { uuid }),
  setActive: (uuid: string) => invoke<void>('mc_set_active', { uuid }),
};

/** Skin-Kopf eines Spielers (öffentlicher Dienst, nur Bild) */
export const headUrl = (uuid: string, size = 32) => `https://mc-heads.net/avatar/${uuid}/${size}`;

export type DiscoverKind = 'mods' | 'modpacks' | 'resourcepacks' | 'shaderpacks';

export interface Query {
  query: string; kind: DiscoverKind; source: 'both' | 'modrinth' | 'curseforge'; loaders: string[]; version: string;
  categories: string[]; env: '' | 'client' | 'server'; sort: 'relevance' | 'downloads' | 'newest' | 'updated'; offset: number; limit: number;
}
export interface Hit {
  source: 'modrinth' | 'curseforge'; id: string; slug: string; title: string; description: string; icon: string;
  author: string; downloads: number; updated: string; loaders: string[]; server: boolean; url: string;
}
export interface SearchResult { hits: Hit[]; total: number; notes: string[] }
export interface Tracked { kind: string; file: string; source: string; project_id: string; version_id: string; version_name: string; title: string; icon: string }
export interface Manual { title: string; url: string; filename: string }
export interface InstallResult { installed: string[]; manual: Manual[]; skipped: string[] }
export interface Update { kind: string; file: string; title: string; source: string; project_id: string; current: string; latest: string }
export interface UpdateResult { updated: number; manual: Manual[]; errors: string[] }
export interface Importable { source: 'curseforge' | 'modrinth'; name: string; path: string; mc_version: string; loader: string; loader_version: string; mods: number }

// ---------- Server ----------
export interface ServerInfo {
  id: string; name: string; mc_version: string; loader: string; loader_version: string; ram_mb: number; port: number;
  installed: boolean; color: string; origin: string; created: number; last_started: number;
  auto_start: boolean; auto_stop_minutes: number; backup_minutes: number; backup_keep: number; upnp: boolean;
  status: 'stopped' | 'starting' | 'online' | 'sleeping'; players: string[]; since: number; eula: boolean;
}
export interface World { name: string; active: boolean; size: number; modified: number }
export interface Backup { file: string; size: number; created: number }
export interface Players { online: string[]; ops: string[]; whitelist: string[]; banned: string[] }

export const srvapi = {
  list: () => invoke<ServerInfo[]>('srv_list'),
  create: (a: { name: string; mcVersion: string; loader: string; loaderVersion: string; ramMb: number; port: number; acceptEula: boolean }) =>
    invoke<ServerInfo>('srv_create', a),
  createFromPack: (project: string, version: string, acceptEula: boolean) => invoke<ServerInfo>('srv_create_from_pack', { project, version, acceptEula }),
  update: (id: string, patch: Partial<Pick<ServerInfo, 'name' | 'ram_mb' | 'port' | 'auto_start' | 'auto_stop_minutes' | 'backup_minutes' | 'backup_keep' | 'upnp'>>) =>
    invoke<ServerInfo>('srv_update', { id, patch }),
  remove: (id: string) => invoke<void>('srv_delete', { id }),
  reinstall: (id: string) => invoke<void>('srv_reinstall', { id }),
  acceptEula: (id: string) => invoke<void>('srv_accept_eula', { id }),
  start: (id: string) => invoke<void>('srv_start', { id }),
  stop: (id: string) => invoke<void>('srv_stop', { id }),
  kill: (id: string) => invoke<void>('srv_kill', { id }),
  send: (id: string, cmd: string) => invoke<void>('srv_send', { id, cmd }),
  log: (id: string) => invoke<string[]>('srv_log', { id }),
  properties: (id: string) => invoke<Record<string, string>>('srv_properties', { id }),
  saveProperties: (id: string, values: Record<string, string>) => invoke<void>('srv_save_properties', { id, values }),
  players: (id: string) => invoke<Players>('srv_players', { id }),
  stats: (id: string) => invoke<{ cpu: number; ram_mb: number }>('srv_stats', { id }),
  worlds: (id: string) => invoke<World[]>('srv_worlds', { id }),
  setWorld: (id: string, name: string) => invoke<void>('srv_set_world', { id, name }),
  deleteWorld: (id: string, name: string) => invoke<void>('srv_delete_world', { id, name }),
  importWorld: (id: string, instance: string, save: string) => invoke<string>('srv_import_world', { id, instance, save }),
  backups: (id: string) => invoke<Backup[]>('srv_backups', { id }),
  backupNow: (id: string) => invoke<Backup>('srv_backup_now', { id }),
  restore: (id: string, file: string) => invoke<void>('srv_restore', { id, file }),
  deleteBackup: (id: string, file: string) => invoke<void>('srv_delete_backup', { id, file }),
  net: (id: string) => invoke<{ lan: string; port: number }>('srv_net', { id }),
  upnp: (id: string) => invoke<string>('srv_upnp', { id }),
  openFolder: (id: string) => invoke<void>('srv_open_folder', { id }),
};
