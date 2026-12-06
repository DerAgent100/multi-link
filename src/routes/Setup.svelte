<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type GameInfo } from '../lib/api';
  import { app, saveSettings, refreshGames } from '../lib/stores.svelte';
  import { t, lang } from '../lib/i18n/index.svelte';
  import AccountsForm from '../lib/components/AccountsForm.svelte';
  import HotkeyInput from '../lib/components/HotkeyInput.svelte';
  import Toggle from '../lib/components/Toggle.svelte';

  const steps = ['language', 'games', 'accounts', 'overlay', 'done'];
  let step = $state(0);
  let games = $state<GameInfo[]>([]);
  let selected = $state<Record<string, boolean>>({});
  const s = $derived(app.settings!);

  onMount(async () => {
    games = await api.scanGames();
    // Gefundene Spiele vorauswählen, Destiny 1 (Konsole) nur wenn schon gewählt
    selected = Object.fromEntries(games.map((g) => [g.id, s.enabled_games.length ? s.enabled_games.includes(g.id) : g.installed]));
  });

  async function setLang(code: 'de' | 'en') {
    lang.code = code;
    await saveSettings({ ...s, language: code });
  }

  async function next() {
    if (steps[step] === 'games') {
      const ids = Object.entries(selected).filter(([, v]) => v).map(([k]) => k);
      await saveSettings({ ...s, enabled_games: ids.length ? ids : games.map((g) => g.id) });
      await refreshGames();
    }
    step = Math.min(step + 1, steps.length - 1);
  }

  async function finish() {
    await saveSettings({ ...s, setup_done: true });
    await refreshGames();
  }
</script>

<div class="wizard">
  <div class="steps">
    {#each steps as st, i}
      {#if i > 0}<div class="line"></div>{/if}
      <div class="step" class:done={i < step} class:act={i === step}><b>{i < step ? '✓' : i + 1}</b>{t('setup.' + st)}</div>
    {/each}
  </div>

  <div class="content scroll">
    {#if steps[step] === 'language'}
      <h1>{t('setup.hello')}</h1>
      <p class="hint lead">{t('setup.hello_text')}</p>
      <div class="langs">
        <button class="lang" class:on={lang.code === 'de'} onclick={() => setLang('de')}><strong>Deutsch</strong></button>
        <button class="lang" class:on={lang.code === 'en'} onclick={() => setLang('en')}><strong>English</strong></button>
      </div>

    {:else if steps[step] === 'games'}
      <h1>{t('setup.games_title')}</h1>
      <p class="hint lead">{t('setup.games_text')}</p>
      <div class="tiles">
        {#each games as g}
          <button class="tile" class:on={selected[g.id]} style:--c={g.color} onclick={() => (selected[g.id] = !selected[g.id])}>
            <span class="chk">{selected[g.id] ? '✓' : ''}</span>
            <span class="n">{g.name}</span>
            {#if g.installed}<span class="ok small">{g.source} · {t('setup.found')}</span>
            {:else if g.id === 'destiny1'}<span class="hint small">{t('setup.console')}</span>
            {:else}<span class="hint small">{t('setup.not_found')}</span>{/if}
          </button>
        {/each}
      </div>

    {:else if steps[step] === 'accounts'}
      <h1>{t('setup.accounts_title')}</h1>
      <AccountsForm />

    {:else if steps[step] === 'overlay'}
      <h1>{t('setup.overlay_title')}</h1>
      <p class="hint lead">{t('setup.overlay_text')}</p>
      <div class="card">
        <div class="set"><div><div>{t('ov.toggle')}</div><div class="hint">{t('ov.toggle_hint')}</div></div><HotkeyInput value={s.overlay_hotkey} onchange={(v) => saveSettings({ ...s, overlay_hotkey: v })} /></div>
        <div class="set"><div><div>{t('ov.edit')}</div><div class="hint">{t('ov.edit_hint')}</div></div><HotkeyInput value={s.overlay_edit_hotkey} onchange={(v) => saveSettings({ ...s, overlay_edit_hotkey: v })} /></div>
        <div class="set"><div><div>{t('set.autostart')}</div><div class="hint">{t('set.autostart_hint')}</div></div><Toggle checked={s.autostart} onchange={(v) => saveSettings({ ...s, autostart: v })} label={t('set.autostart')} /></div>
      </div>
      <p class="hint">{t('setup.overlay_note')}</p>

    {:else}
      <h1>{t('setup.done_title')}</h1>
      <p class="hint lead">{t('setup.done_text')}</p>
    {/if}
  </div>

  <div class="footer row">
    <button class="btn2" disabled={step === 0} onclick={() => (step -= 1)}>← {t('setup.back')}</button>
    <div class="row">
      {#if step < steps.length - 1}
        {#if step > 0}<button class="btn2" onclick={() => (step += 1)}>{t('setup.skip')}</button>{/if}
        <button class="btn" onclick={next}>{t('setup.next')} →</button>
      {:else}
        <button class="btn" onclick={finish}>{t('setup.finish')} →</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .wizard { height: 100%; display: flex; flex-direction: column; padding: 32px 56px; gap: 26px; }
  .steps { display: flex; align-items: center; gap: 10px; }
  .step { display: flex; align-items: center; gap: 8px; color: var(--muted); font-weight: 600; white-space: nowrap; }
  .step b { width: 28px; height: 28px; border-radius: 50%; border: 1px solid #333a66; display: grid; place-items: center; font-family: var(--font-num); font-size: 13px; }
  .step.done b { background: var(--ok); border-color: var(--ok); color: var(--bg); }
  .step.act { color: var(--text-strong); }
  .step.act b { background: var(--accent); border-color: var(--accent); color: var(--bg); }
  .line { flex: 1; height: 1px; background: #2a2f58; min-width: 20px; }
  .content { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 18px; padding-right: 8px; }
  .lead { font-size: 17px; max-width: 760px; }
  .langs { display: flex; gap: 14px; }
  .lang { background: var(--card); border: 1px solid var(--line); border-radius: var(--radius); padding: 22px 36px; font-size: 20px; color: var(--text-strong); }
  .lang.on { border-color: var(--accent); background: rgba(34, 211, 238, .08); }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 12px; }
  .tile { background: var(--card); border: 1px solid var(--line); border-radius: 10px; padding: 14px; display: flex; flex-direction: column; gap: 6px; text-align: left; }
  .tile.on { border-color: var(--accent); background: rgba(34, 211, 238, .08); }
  .tile .n { font-weight: 700; font-size: 17px; color: var(--text-strong); }
  .chk { width: 20px; height: 20px; border-radius: 5px; border: 1px solid #333a66; display: grid; place-items: center; font-size: 13px; }
  .tile.on .chk { background: var(--accent); border-color: var(--accent); color: var(--bg); }
  .small { font-size: 13px; }
</style>
