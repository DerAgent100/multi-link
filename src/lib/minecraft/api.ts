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
}

export interface DeviceCode { user_code: string; verification_uri: string; expires_in: number }

export interface Progress { id: string; stage: string; done: number; total: number; message: string }

export interface Crash { kind: string; detail: string; mod_id: string | null; action: string }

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
  content: (id: string, kind: ContentKind) => invoke<ContentFile[]>('mc_content', { id, kind }),
  toggle: (id: string, kind: ContentKind, file: string, enabled: boolean) =>
    invoke<string>('mc_toggle_content', { id, kind, file, enabled }),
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
