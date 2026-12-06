import { t } from './i18n/index.svelte';

/** Wandelt Backend-Fehlercodes in verständlichen Text um. */
export function errText(e: unknown): string {
  const s = String(e);
  if (s.startsWith('NO_KEY:')) return t('err.no_key', { key: t('secret.' + s.slice(7)) });
  if (s === 'NO_ACCOUNT') return t('err.no_account');
  if (s === 'NO_STATS') return t('err.no_stats');
  return s;
}

export function needsSetup(e: unknown): boolean {
  const s = String(e);
  return s.startsWith('NO_KEY:') || s === 'NO_ACCOUNT';
}
