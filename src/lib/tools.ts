// Werkzeuge fremder Seiten je Spiel (laufen auf deren Seite, brauchen Internet)
/** window: Seite verbietet Einbettung -> eigenes App-Fenster statt iframe (für alle oder je Eintrag) */
export type ToolSet = { credit: string; host: string; window?: boolean; items: { key: string; url: string; window?: boolean }[] };
const APEX = 'https://apexseasons.online/tools/';
export const TOOLS: Record<string, ToolSet> = {
  minecraft: {
    credit: 'MCStacker, Misode, minecraft.tools, Chunkbase, Minecraft Wiki, NameMC, Planet Minecraft',
    host: 'den jeweiligen Seiten',
    items: [
      { key: 'mc_mcstacker', url: 'https://mcstacker.net/' },
      { key: 'mc_misode', url: 'https://misode.github.io/' },
      { key: 'mc_tools', url: 'https://minecraft.tools/en/' },
      { key: 'mc_chunkbase', url: 'https://www.chunkbase.com/apps/seed-map', window: true },
      { key: 'mc_wiki', url: 'https://minecraft.wiki/', window: true },
      { key: 'mc_namemc', url: 'https://namemc.com/', window: true },
      { key: 'mc_planet', url: 'https://www.planetminecraft.com/', window: true },
    ],
  },
  warthunder: {
    credit: 'PablitoEssasito',
    host: 'pablitoessasito.github.io',
    items: [
      { key: 'wt_bombing', url: 'https://pablitoessasito.github.io/wt-bombing-calculator/' },
      { key: 'wt_battlepass', url: 'https://pablitoessasito.github.io/wt-battlepass-helper/' },
    ],
  },
  wot: {
    credit: 'Wotlytics',
    host: 'wotlytics.com',
    window: true,
    items: ['search',  'leaderboards',  'tanks',  'tank-stats',  'tank-performance',  'compare/tanks',  'compare/players',  'maps',  'equipment',  'commanders',  'battle-pass',  'tank-economics',  'replays',  'server-stats',  'mechanics/spotting',  'mechanics/gunnery',  'medals',  'patches'].map((k) => ({ key: 'wot_' + k.replace(/[-/]/g, '_'), url: 'https://wotlytics.com/' + k + '/' })),
  },
  r6: {
    credit: 'R6Calls, R6Maps, StratRoulette, r6roulette',
    host: 'r6calls.com, r6maps.com, stratroulette.com, r6roulette.com',
    items: [
      { key: 'r6_calls', url: 'https://r6calls.com/' },
      { key: 'r6_maps', url: 'https://www.r6maps.com/' },
      { key: 'r6_strats', url: 'https://stratroulette.com/' },
      { key: 'r6_roulette', url: 'https://r6roulette.com/' },
    ],
  },
  cod: {
    credit: 'WZStats, WZHUB, TrueGameData, Sym',
    host: 'wzstats.gg, wzhub.gg, truegamedata.com, sym.gg',
    items: [
      { key: 'cod_wzstats', url: 'https://wzstats.gg/' },
      { key: 'cod_camos', url: 'https://wzstats.gg/bo7/camo-tracker' },
      { key: 'cod_wzhub', url: 'https://wzhub.gg/' },
      { key: 'cod_tgd', url: 'https://www.truegamedata.com/' },
      { key: 'cod_sym', url: 'https://sym.gg/' },
    ],
  },
  apex: {
    credit: 'apexseasons.online',
    host: 'apexseasons.online',
    items: [
      'weapon-stats', 'ranked-calculator', 'ranked-split', 'battle-pass-calculator', 'apex-pack-calculator',
      'collection-event-calculator', 'team-comp-builder', 'random-legend-picker', 'ring-damage',
      'reticle-color-picker', 'launch-options-generator',
    ].map((k) => ({ key: 'apex_' + k.replace(/-/g, '_'), url: APEX + k + '/' })),
  },
};
