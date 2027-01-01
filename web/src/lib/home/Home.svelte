<script lang="ts">
  import { fold } from '../core';
  import type { Shelf } from '../files/shelf.svelte';
  import { BROWSER_ROOM } from '../files/store';
  import { fileKind, tr } from '../i18n';
  import FileSign from './FileSign.svelte';
  import * as icons from './icons';
  import ManageSheet from './ManageSheet.svelte';
  import NewSheet from './NewSheet.svelte';
  import Picture from './Picture.svelte';
  import { editedLabel, megabytes } from './time';
  import Values from './Values.svelte';

  let {
    shelf,
    dark,
    onopen,
    onsettings,
    onpick,
  }: {
    shelf: Shelf;
    dark: boolean;
    onopen: (id: number) => void;
    onsettings: () => void;
    onpick: () => void;
  } = $props();

  /** The share of the browser's room from which the list warns that it is running out. */
  const NEARLY_FULL = 0.9;
  /** The widths of the name and of the line under it in the rows shown while the files are read. */
  const LOADING: [number, number][] = [
    [210, 145],
    [170, 125],
    [240, 160],
    [150, 115],
    [200, 140],
    [180, 130],
    [220, 150],
  ];
  /** How long a finger rests on a row before its actions open. */
  const HOLD_MS = 500;
  /** A finger that moves further than this, in pixels, is scrolling, not holding. */
  const HOLD_SLOP = 10;

  let query = $state('');
  let byName = $state(false);
  let creating = $state(false);
  let managing: number | null = $state(null);
  let field: HTMLInputElement | undefined = $state();
  let list: HTMLDivElement | undefined = $state();
  let hold: { timer: number; x: number; y: number } | null = null;
  let held = false;

  /** The files the search finds, in the order chosen. */
  const shown = $derived.by(() => {
    const words = fold(query).split(/\s+/).filter(Boolean);
    const found = shelf.files.filter((file) => {
      const row = fold(`${file.title} ${fileKind(file.kind)}`);
      return words.every((word) => row.includes(word));
    });
    if (byName) return [...found].sort((a, b) => (fold(a.title) < fold(b.title) ? -1 : fold(a.title) > fold(b.title) ? 1 : 0));
    return found;
  });
  const count = $derived(String(shelf.files.length));
  const share = $derived(shelf.used / BROWSER_ROOM);
  const used = $derived(megabytes(shelf.used));
  const room = megabytes(BROWSER_ROOM);
  const emptyDrawing = $derived(drawing(dark));

  /** The empty screen's illustration in the theme, as the GPUI app recolours the book's drawing. */
  function drawing(isDark: boolean): string {
    const colors: [string, string][] = isDark
      ? [
          ['#0A0A0A', '#EDEDED'],
          ['#FFFFFF', '#161616'],
          ['#F6F6F6', '#1A1A1A'],
          ['#ECECEC', '#222222'],
          ['#F4F4F4', '#1C1C1C'],
          ['#EAEAEA', '#242424'],
          ['#DEDEDE', '#2A2A2A'],
          ['#E6E6E6', '#262626'],
          ['#C8C8C8', '#3A3A3A'],
          ['#B5B5B5', '#555555'],
          ['#4D41D2', '#FF5C72'],
          ['#3A2FB4', '#D9485E'],
          ['#6E64E6', '#FF8A99'],
        ]
      : [
          ['#4D41D2', '#C41E3A'],
          ['#3A2FB4', '#A81832'],
          ['#6E64E6', '#D94A62'],
        ];
    const svg = colors.reduce((text, [from, to]) => text.replaceAll(from, to), icons.emptyDrawing);
    return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  }

  function startHold(event: PointerEvent, id: number) {
    if (event.pointerType === 'mouse') return;
    held = false;
    cancelHold();
    hold = {
      x: event.clientX,
      y: event.clientY,
      timer: window.setTimeout(() => {
        held = true;
        hold = null;
        managing = id;
      }, HOLD_MS),
    };
  }

  function moveHold(event: PointerEvent) {
    if (hold && Math.hypot(event.clientX - hold.x, event.clientY - hold.y) > HOLD_SLOP) cancelHold();
  }

  function cancelHold() {
    if (hold) window.clearTimeout(hold.timer);
    hold = null;
  }

  function openRow(id: number) {
    if (held) {
      held = false;
      return;
    }
    onopen(id);
  }

  function created(id: number | null) {
    creating = false;
    if (id !== null) onopen(id);
  }

  /** Letting go of the search field, and so of the keyboard, when the list is touched. */
  function leaveSearch() {
    if (field && document.activeElement === field) field.blur();
  }
</script>

<div class="home">
  <header class="top brand">
    <span class="mark" aria-hidden="true">{@html dark ? icons.markDark : icons.markLight}</span>
    <span class="word">cardinal</span>
    <button class="icon bar" aria-label={tr('phone.settings')} title={tr('phone.settings')} disabled={shelf.loading} onclick={onsettings}>{@html icons.settings}</button>
  </header>

  <div class="title">
    <h1>{tr('phone.files')}</h1>
    <p class="count">
      {#if shelf.loading}
        <span class="bone" style:width="120px" style:height="10px"></span>
      {:else if !shelf.files.length}
        {tr('phone.in_this_browser')}
      {:else}
        <Values text={tr('phone.in_this_browser_count', { count })} values={[count]} />
      {/if}
    </p>
  </div>

  {#if shelf.loading || shelf.files.length}
    <div class="tools">
      <label class="search">
        <span class="glyph" aria-hidden="true">{@html icons.search}</span>
        <input
          bind:this={field}
          bind:value={query}
          type="search"
          enterkeyhint="search"
          autocomplete="off"
          placeholder={tr('phone.search')}
          aria-label={tr('phone.search')}
          onkeydown={(event) => event.key === 'Enter' && field?.blur()}
        />
        {#if query}
          <button class="icon muted clear" aria-label={tr('phone.search_clear')} title={tr('phone.search_clear')} onclick={() => (query = '')}>
            {@html icons.close}
          </button>
        {/if}
      </label>
      <button class="button secondary sort" aria-label={byName ? tr('phone.sort_name') : tr('phone.sort_recent')} onclick={() => (byName = !byName)}>
        {@html icons.sort}<span>{byName ? tr('phone.sort_name') : tr('phone.sort_recent')}</span>
      </button>
    </div>
  {/if}

  {#if shelf.failure}
    <div class="notice failure" role="alert">
      <div class="words">
        <strong>{shelf.failure.title}</strong>
        <span>{shelf.failure.detail}</span>
      </div>
      <button class="icon muted" aria-label={tr('phone.close')} title={tr('phone.close')} onclick={() => (shelf.failure = null)}>{@html icons.close}</button>
    </div>
  {/if}

  <div class="body" onpointerdown={leaveSearch} onscroll={leaveSearch} role="presentation">
    {#if shelf.loading}
      <div class="rows" aria-hidden="true">
        {#each LOADING as [name, line], i (i)}
          <div class={['row', { lined: i > 0 }]}>
            <span class="thumb placeholder"></span>
            <span class="bones">
              <span class="bone" style:width="{name}px" style:height="12px"></span>
              <span class="bone" style:width="{line}px" style:height="10px"></span>
            </span>
          </div>
        {/each}
      </div>
    {:else if !shelf.files.length}
      <div class="empty">
        <img src={emptyDrawing} width="240" height="180" alt="" />
        <h2>{tr('phone.empty_title')}</h2>
        <p>{tr('phone.empty_detail')}</p>
      </div>
    {:else if !shown.length}
      <p class="none">{tr('phone.no_results')}</p>
    {:else}
      <div class="rows" bind:this={list}>
        {#if share >= NEARLY_FULL}
          <div class="notice warning">
            <span class="glyph" aria-hidden="true">{@html icons.alert}</span>
            <div class="words">
              <strong>{tr('phone.storage_low_title')}</strong>
              <span><Values text={tr('phone.storage_low', { used, room })} values={[used, room]} /></span>
              <span class="meter"><span style:width="{Math.min(share, 1) * 100}%"></span></span>
            </div>
          </div>
        {/if}
        {#each shown as file, i (file.id)}
          {const edited = $derived(editedLabel(file.edited))}
          <div class={['row', { lined: i > 0 }]}>
            <button
              class="open"
              aria-label={file.title}
              onclick={() => openRow(file.id)}
              onpointerdown={(event) => startHold(event, file.id)}
              onpointermove={moveHold}
              onpointerup={cancelHold}
              onpointercancel={cancelHold}
              oncontextmenu={(event) => event.preventDefault()}
            >
              <span class="thumb">
                {#if file.kind === 'paper' || file.kind === 'presentation'}
                  <FileSign kind={file.kind} width={48} />
                {:else}
                  {#key file.text}
                    <Picture text={file.text} {dark} width={56} height={56} margin={4} />
                  {/key}
                {/if}
              </span>
              <span class="words">
                <span class="name">{file.title}</span>
                <span class="detail">{edited ? `${fileKind(file.kind)} · ${edited}` : fileKind(file.kind)}</span>
              </span>
            </button>
            <button class="icon muted" aria-label={tr('phone.more')} title={tr('phone.more')} onclick={() => (managing = file.id)}>{@html icons.more}</button>
          </div>
        {/each}
        <div class="after"></div>
      </div>
    {/if}
    {#if shelf.loading || shelf.files.length}
      <div class="fade" aria-hidden="true"></div>
    {/if}
  </div>

  <div class="actions">
    <button class="button secondary" disabled={shelf.loading} onclick={onpick}>{@html icons.upload}<span>{tr('phone.open_file')}</span></button>
    <button class="button primary" disabled={shelf.loading} onclick={() => (creating = true)}>{@html icons.plus}<span>{tr('phone.new')}</span></button>
  </div>

  {#if creating}
    <NewSheet {shelf} {dark} onclose={() => (creating = false)} oncreated={created} />
  {/if}
  {#if managing !== null}
    <ManageSheet {shelf} id={managing} onclose={() => (managing = null)} />
  {/if}
</div>

<style>
  .home {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-top: env(safe-area-inset-top);
    background: var(--chrome);
    overflow: hidden;
  }
  .brand {
    padding: 0 4px 0 16px;
    gap: 8px;
  }
  .mark {
    width: 24px;
    height: 24px;
    flex: none;
    display: grid;
    place-items: center;
  }
  .mark :global(svg) {
    width: 24px;
    height: 24px;
  }
  .word {
    flex: 1;
    font: 600 18px/20px 'Geist', sans-serif;
  }
  .title {
    flex: none;
    padding: 8px 16px 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  h1 {
    margin: 0;
    font: 600 28px/34px 'Geist', sans-serif;
  }
  .count {
    margin: 0;
    height: 20px;
    display: flex;
    align-items: center;
    font: 400 14px/20px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .bone {
    display: block;
    border-radius: 3px;
    background: var(--placeholder);
  }
  .tools {
    flex: none;
    display: flex;
    gap: 8px;
    padding: 17px 16px 7px;
  }
  .search {
    flex: 1;
    min-width: 0;
    height: 44px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 0 0 12px;
    border-radius: var(--radius-control);
    background: var(--recessed);
    color: var(--text-faint);
  }
  .search:focus-within {
    box-shadow: 0 0 0 1px var(--accent), 0 0 0 3px var(--accent-wash);
  }
  .glyph {
    flex: none;
    display: grid;
    place-items: center;
  }
  .glyph :global(svg) {
    width: 20px;
    height: 20px;
  }
  .search input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    padding: 0 12px 0 0;
    background: none;
    outline: none;
    box-shadow: none;
    color: var(--text);
    font: 400 16px/22px 'Geist', sans-serif;
  }
  .search input::placeholder {
    color: var(--text-faint);
  }
  .search input::-webkit-search-cancel-button {
    display: none;
  }
  .search .clear {
    margin-left: -12px;
  }
  .sort {
    flex: none;
    gap: 6px;
    padding: 0 12px 0 10px;
    background: var(--chrome);
    font: 400 14px/20px 'Geist', sans-serif;
  }
  .body {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .rows {
    height: 100%;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .row {
    position: relative;
    height: 72px;
    display: flex;
    align-items: center;
    padding-right: 4px;
  }
  .row.lined::before {
    content: '';
    position: absolute;
    top: 0;
    left: 84px;
    right: 4px;
    height: 1px;
    background: var(--hairline);
  }
  .open {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding-left: 16px;
    text-align: left;
    color: var(--text);
    -webkit-touch-callout: none;
    user-select: none;
  }
  .open:active {
    background: var(--hover);
  }
  .thumb {
    position: relative;
    flex: none;
    width: 56px;
    height: 56px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    background: var(--sheet);
    overflow: hidden;
  }
  .thumb::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 7px;
    box-shadow: inset 0 0 0 1px var(--hairline-strong);
  }
  .thumb.placeholder {
    margin-left: 16px;
    border-radius: 4px;
    background: var(--placeholder);
  }
  .thumb.placeholder::after {
    content: none;
  }
  .bones {
    margin-left: 12px;
    padding-top: 5px;
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  .words {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name,
  .detail {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name {
    font: 400 16px/22px 'Geist', sans-serif;
  }
  .detail {
    font: 400 13px/18px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .after {
    height: 24px;
  }
  .fade {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 24px;
    pointer-events: none;
    background: linear-gradient(to bottom, transparent, var(--chrome));
  }
  .empty {
    height: 100%;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 80px 16px 0;
    text-align: center;
  }
  .empty img {
    flex: none;
  }
  .empty h2 {
    margin: 16px 0 0;
    font: 600 17px/20px 'Geist', sans-serif;
  }
  .empty p {
    margin: 4px 0 0;
    max-width: 280px;
    font: 400 15px/22px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .none {
    margin: 0;
    padding: 24px 32px 0;
    text-align: center;
    font: 400 15px/22px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .notice {
    flex: none;
    display: flex;
    gap: 12px;
    margin: 16px 16px 4px;
    padding: 12px;
    border-radius: var(--radius-menu);
  }
  .notice strong {
    font: 600 15px/20px 'Geist', sans-serif;
  }
  .notice .words span {
    font: 400 13px/18px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .failure {
    background: var(--danger-wash);
  }
  .failure .icon {
    margin: -12px -12px 0 0;
  }
  .warning {
    background: var(--warning-wash);
  }
  .warning .glyph {
    color: var(--warning);
    align-self: flex-start;
  }
  .warning .meter {
    display: block;
    height: 4px;
    margin-top: 10px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    overflow: hidden;
  }
  .warning .meter span {
    display: block;
    height: 100%;
    background: var(--warning);
  }
  .actions {
    flex: none;
    display: flex;
    gap: 8px;
    padding: 12px 16px max(12px, calc(env(safe-area-inset-bottom) + 8px));
    border-top: 1px solid var(--hairline);
    background: var(--chrome);
  }
  .actions .button {
    flex: 1;
  }
</style>
