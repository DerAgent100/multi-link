import de from './de.json';
import en from './en.json';

type Dict = Record<string, string>;
const dicts: Record<string, Dict> = { de, en };

export const lang = $state({ code: 'de' as 'de' | 'en' });

/** Übersetzt einen Schlüssel. Platzhalter: {name} */
export function t(key: string, vars?: Record<string, string | number>): string {
  let s = dicts[lang.code]?.[key] ?? dicts.de[key] ?? key;
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}

/** Relatives Datum: "vor 2 Std", "gestern" ... */
export function ago(unix: number): string {
  const diff = Date.now() / 1000 - unix;
  if (diff < 3600) return t('time.min', { n: Math.max(1, Math.round(diff / 60)) });
  if (diff < 86400) return t('time.hours', { n: Math.round(diff / 3600) });
  if (diff < 172800) return t('time.yesterday');
  return t('time.days', { n: Math.round(diff / 86400) });
}
