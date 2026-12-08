import { listen } from '@tauri-apps/api/event';
import { mc } from './minecraft/store.svelte';
import { api, type GameInfo, type Live, type SecretName, type Settings } from './api';
import { lang } from './i18n/index.svelte';

export type Page = 'dashboard' | 'stats' | 'friends' | 'news' | 'settings' | 'game';

export const app = $state({
  ready: false,
  page: 'dashboard' as Page,
  game: null as string | null,
  gameTab: 'overview',
  settingsTab: 'general',
  settings: null as Settings | null,
  games: [] as GameInfo[],
  live: { running: null, since: 0 } as Live,
  secrets: {} as Record<SecretName, boolean>,
  toast: '' as string,
});

export function go(page: Page, game: string | null = null) {
  app.page = page;
  app.game = game;
  if (page === 'game') app.gameTab = 'overview';
}

export function openSettings(tab: string) {
  app.settingsTab = tab;
  go('settings');
}

export function toast(msg: string) {
  app.toast = msg;
  setTimeout(() => { if (app.toast === msg) app.toast = ''; }, 3500);
}

export async function refreshGames() {
  app.games = await api.listGames();
}

export async function saveSettings(s: Settings) {
  const errors = await api.saveSettings(s);
  app.settings = s;
  lang.code = s.language;
  if (errors.length) toast(errors.join(' · '));
}

export async function init() {
  const [settings, games, live, secrets] = await Promise.all([
    api.getSettings(), api.listGames(), api.liveStatus(), api.secretStatus(),
  ]);
  app.settings = settings;
  lang.code = settings.language;
  app.games = games;
  app.live = live;
  app.secrets = secrets;
  app.ready = true;

  await listen<Live>('game-status', async (e) => {
    app.live = e.payload;
    await refreshGames();
  });
  // Vom Backend geänderte Einstellungen übernehmen (z. B. neues Minecraft-Konto)
  await listen<Settings>('settings-changed', (e) => {
    app.settings = e.payload;
  });
  // Aus dem Minecraft-Log-Fenster: Instanz in Multi Link zeigen
  await listen<{ id: string }>('mc-select', (e) => {
    go('game', 'minecraft');
    mc.selected = e.payload.id;
    mc.page = 'instances';
  });
  // Spielzeit-Anzeige jede Minute auffrischen
  setInterval(refreshGames, 60_000);
}

export function enabledGames(): GameInfo[] {
  return app.games.filter((g) => g.enabled);
}

export function gameById(id: string | null): GameInfo | undefined {
  return app.games.find((g) => g.id === id);
}
