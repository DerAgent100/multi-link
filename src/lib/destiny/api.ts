import { invoke } from '@tauri-apps/api/core';
import type { DInventory, DStatus, Loadout, OptOutput, OptRequest, Progress, TagInfo, Vendor } from './types';

export const dapi = {
  status: () => invoke<DStatus>('destiny_status'),
  login: () => invoke<void>('destiny_login'),
  loginCode: (code: string) => invoke<void>('destiny_login_code', { code }),
  logout: () => invoke<void>('destiny_logout'),
  inventory: (version: number, force = false) => invoke<DInventory>('destiny_inventory', { version, force }),
  tags: () => invoke<Record<string, TagInfo>>('destiny_tags'),
  setTag: (itemId: string, info: TagInfo) => invoke<void>('destiny_set_tag', { itemId, info }),
  move: (version: number, itemId: string, target: string, equip: boolean) => invoke<DInventory>('destiny_move', { version, itemId, target, equip }),
  lock: (itemId: string, locked: boolean) => invoke<DInventory>('destiny_lock', { itemId, locked }),
  loadouts: (version: number) => invoke<Loadout[]>('destiny_loadouts', { version }),
  saveLoadout: (loadout: Loadout) => invoke<number>('destiny_save_loadout', { loadout }),
  deleteLoadout: (id: number) => invoke<void>('destiny_delete_loadout', { id }),
  loadoutFromEquipped: (version: number, character: string, name: string) => invoke<number>('destiny_loadout_from_equipped', { version, character, name }),
  applyLoadout: (id: number, character: string) => invoke<DInventory>('destiny_apply_loadout', { id, character }),
  importDim: (text: string) => invoke<{ tags: number; loadouts: number }>('destiny_import_dim', { text }),
  reloadWishlists: () => invoke<number>('destiny_reload_wishlists'),
  optimize: (request: OptRequest) => invoke<OptOutput>('destiny_optimize', { request }),
  progress: () => invoke<Progress>('destiny_progress'),
  vendors: (character: string) => invoke<Vendor[]>('destiny_vendors', { character }),
  invpanelToggle: () => invoke<void>('invpanel_toggle'),
  invpanelCollapse: (collapsed: boolean) => invoke<void>('invpanel_collapse', { collapsed }),
};
