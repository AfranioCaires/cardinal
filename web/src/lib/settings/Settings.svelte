<script lang="ts">
  import { languageList, repository, version } from '../core';
  import { BROWSER_ROOM, type Mode } from '../files/store';
  import * as icons from '../home/icons';
  import { megabytes } from '../home/time';
  import Values from '../home/Values.svelte';
  import { tr } from '../i18n';

  let {
    page,
    mode,
    language,
    used,
    files,
    onpage,
    onback,
    onmode,
    onlanguage,
  }: {
    page: 'main' | 'language' | 'credits';
    mode: Mode;
    /** The language chosen, or `null` when the interface follows the system's. */
    language: string | null;
    used: number;
    files: number;
    onpage: (page: 'main' | 'language' | 'credits') => void;
    onback: () => void;
    onmode: (mode: Mode) => void;
    onlanguage: (code: string | null) => void;
  } = $props();

  const MODES: { mode: Mode; key: string; icon: string }[] = [
    { mode: 'system', key: 'themes.mode.system', icon: icons.contrast },
    { mode: 'light', key: 'themes.mode.light', icon: icons.sun },
    { mode: 'dark', key: 'themes.mode.dark', icon: icons.moon },
  ];

  /** The fonts and icons the app ships, as the desktop credits them (crates/cardinal/src/panels/settings/credits.rs). */
  const CREDITS: [string, [string, string, string][]][] = [
    [
      'settings.credits.fonts',
      [
        ['Inter', 'OFL 1.1', 'github.com/rsms/inter'],
        ['Geist', 'OFL 1.1', 'github.com/vercel/geist-font'],
        ['Ancolia Mono', 'MIT', 'github.com/AfranioCaires/ancolia'],
        ['Excalifont', 'OFL 1.1', 'excalidraw.com'],
      ],
    ],
    [
      'settings.credits.icons',
      [
        ['Kubai Icons', 'MIT', 'icons.kubai.design'],
        ['Simple Icons', 'CC0 1.0', 'simpleicons.org'],
        ['Phosphor Icons', 'MIT', 'github.com/phosphor-icons/core'],
      ],
    ],
    [
      'settings.credits.libraries',
      [
        ['Svelte', 'MIT', 'svelte.dev'],
        ['Typst', 'Apache 2.0', 'typst.app'],
      ],
    ],
  ];

  const languages = languageList();
  const chosen = $derived(languages.find((entry) => entry.code === language));
  const shownName = $derived(chosen?.name ?? tr('phone.language_system'));
  const usedLabel = $derived(megabytes(used));
  const room = megabytes(BROWSER_ROOM);
  const titles = { main: 'phone.settings', language: 'settings.language', credits: 'phone.credits' };
</script>

<div class="settings">
  <div class="top">
    <button class="back" onclick={onback}>
      {@html icons.back}<span>{page === 'main' ? tr('phone.files') : tr('phone.settings')}</span>
    </button>
  </div>
  <div class="scroll">
    <h1>{tr(titles[page])}</h1>
    {#if page === 'main'}
      <section>
        <h2>{tr('settings.page.appearance')}</h2>
        <div class="card theme">
          <span class="row-label">{tr('phone.theme')}</span>
          <div class="segments" role="radiogroup" aria-label={tr('phone.theme')}>
            {#each MODES as option (option.mode)}
              <button
                class={['segment', { picked: mode === option.mode }]}
                role="radio"
                aria-checked={mode === option.mode}
                onclick={() => onmode(option.mode)}
              >
                {@html option.icon}<span>{tr(option.key)}</span>
              </button>
            {/each}
          </div>
        </div>
        <div class="card">
          <button class="row" onclick={() => onpage('language')}>
            <span class="label">{tr('settings.language')}</span>
            <span class="value">{shownName}</span>
            <span class="sign">{@html icons.forward}</span>
          </button>
        </div>
      </section>
      <section>
        <h2>{tr('phone.storage')}</h2>
        <div class="card">
          <div class="usage">
            <div class="line">
              <span>{tr('phone.in_this_browser')}</span>
              <span class="value"><Values text={tr('phone.storage_used', { used: usedLabel, room })} values={[usedLabel, room]} /></span>
            </div>
            <span class="meter"><span style:width="{Math.min(used / BROWSER_ROOM, 1) * 100}%"></span></span>
          </div>
          <div class="row">
            <span class="label">{tr('phone.files')}</span>
            <span class="value mono">{files}</span>
          </div>
        </div>
      </section>
      <section>
        <h2>{tr('settings.page.about')}</h2>
        <div class="card">
          <div class="row">
            <span class="label">{tr('phone.version')}</span>
            <span class="value mono">{version()}</span>
          </div>
          <button class="row" onclick={() => onpage('credits')}>
            <span class="label">{tr('phone.credits')}</span>
            <span class="sign">{@html icons.forward}</span>
          </button>
          <a class="row" href={repository()} target="_blank" rel="noopener">
            <span class="label">{tr('phone.source_code')}</span>
            <span class="sign">{@html icons.external}</span>
          </a>
        </div>
      </section>
    {:else if page === 'language'}
      <section>
        <div class="card">
          <button class="row" onclick={() => onlanguage(null)} aria-pressed={language === null}>
            <span class="label">{tr('phone.language_system')}</span>
            {#if language === null}<span class="check">{@html icons.check}</span>{/if}
          </button>
          {#each languages as entry (entry.code)}
            <button class="row" onclick={() => onlanguage(entry.code)} aria-pressed={language === entry.code}>
              <span class="label">{entry.name}</span>
              {#if language === entry.code}<span class="check">{@html icons.check}</span>{/if}
            </button>
          {/each}
        </div>
      </section>
    {:else}
      {#each CREDITS as [title, credits] (title)}
        <section>
          <h2>{tr(title)}</h2>
          <div class="card">
            {#each credits as [name, license, link] (name)}
              <a class="row" href="https://{link}" target="_blank" rel="noopener">
                <span class="label">{name}</span>
                <span class="value">{license}</span>
                <span class="sign">{@html icons.external}</span>
              </a>
            {/each}
          </div>
        </section>
      {/each}
    {/if}
  </div>
</div>

<style>
  .settings {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-top: env(safe-area-inset-top);
    background: var(--panel);
  }
  .back {
    height: 44px;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 12px 0 8px;
    border-radius: var(--radius-control);
    font: 400 16px/22px 'Geist', sans-serif;
    color: var(--text);
  }
  .back :global(svg) {
    width: 24px;
    height: 24px;
  }
  .back:active {
    background: var(--pressed);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 4px 16px calc(env(safe-area-inset-bottom) + 16px);
  }
  h1 {
    margin: 0;
    padding: 0 4px;
    font: 600 28px/34px 'Geist', sans-serif;
  }
  section {
    margin-top: 24px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 {
    margin: 0 0 -4px;
    padding: 0 4px;
    font: 400 13px/18px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .card {
    position: relative;
    border-radius: var(--radius-menu);
    background: var(--raised);
    box-shadow: inset 0 0 0 1px var(--hairline);
    overflow: hidden;
  }
  .card > * + * {
    box-shadow: inset 0 1px 0 var(--hairline);
  }
  .row {
    width: 100%;
    height: 52px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px 0 16px;
    text-align: left;
    text-decoration: none;
    color: var(--text);
    font: 400 16px/22px 'Geist', sans-serif;
  }
  button.row:active,
  a.row:active {
    background: var(--hover);
  }
  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .value {
    flex: none;
    font: 400 15px/20px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .value.mono {
    font-family: 'Ancolia Mono', ui-monospace, monospace;
  }
  .sign,
  .check {
    display: grid;
    color: var(--text-faint);
  }
  .check {
    color: var(--text);
  }
  .sign :global(svg),
  .check :global(svg) {
    width: 20px;
    height: 20px;
  }
  .theme {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 12px 12px 16px;
  }
  .row-label {
    height: 20px;
    display: flex;
    align-items: center;
    font: 400 16px/22px 'Geist', sans-serif;
  }
  .segments {
    display: flex;
    padding: 2px;
    gap: 2px;
    border-radius: var(--radius-control);
    background: var(--recessed);
  }
  .segment {
    flex: 1;
    min-width: 0;
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border-radius: 6px;
    font: 400 14px/20px 'Geist', sans-serif;
    color: var(--text-muted);
    transition: background-color 120ms ease, color 120ms ease;
  }
  .segment :global(svg) {
    width: 18px;
    height: 18px;
    flex: none;
  }
  .segment.picked {
    background: var(--raised);
    color: var(--text);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.08), 0 2px 6px rgb(0 0 0 / 0.04);
  }
  :global(:root[data-theme='dark']) .segment.picked {
    background: var(--hairline-strong);
    box-shadow: none;
  }
  .usage {
    padding: 14px 12px 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .line {
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font: 400 16px/22px 'Geist', sans-serif;
  }
  .meter {
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--hairline-strong);
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--text);
  }
</style>
