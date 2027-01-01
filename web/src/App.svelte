<script lang="ts">
  import { onMount } from 'svelte';
  import markLight from '../../crates/cardinal/assets/logo/cardinal-mark.svg?raw';
  import markDark from '../../crates/cardinal/assets/logo/cardinal-mark-dark.svg?raw';
  import folderOpen from '../../crates/cardinal/assets/ui-icons/folder-open.svg?raw';
  import { load, open, themeOf, type Entry, type Reader } from './lib/core';
  import DiagramView from './lib/DiagramView.svelte';
  import DocumentView from './lib/DocumentView.svelte';
  import { kindLabel, tr } from './lib/i18n';

  const scheme = matchMedia('(prefers-color-scheme: dark)');

  let dark = $state(scheme.matches);
  let ready = $state(false);
  let reader: Reader | null = $state(null);
  let project = $state('');
  let entries: Entry[] = $state([]);
  let selected = $state('');
  let failure = $state('');
  let dropping = $state(false);
  let input: HTMLInputElement;

  const sheet = $derived(ready ? themeOf(dark).sheet : 'transparent');
  const diagrams = $derived(entries.filter((entry) => entry.kind !== 'paper'));
  const documents = $derived(entries.filter((entry) => entry.kind === 'paper'));
  const chosen = $derived(entries.find((entry) => entry.id === selected));

  async function read(file: File) {
    failure = '';
    try {
      await load();
      const next = open(new Uint8Array(await file.arrayBuffer()));
      reader?.free();
      reader = next;
      project = next.name() || file.name;
      entries = JSON.parse(next.models());
      selected = entries[0]?.id ?? '';
    } catch (error) {
      console.error(error);
      failure = `${tr('phone.open_failed_name', { name: file.name })}. ${tr('phone.open_unreadable')}`;
    }
  }

  function picked(event: Event) {
    const file = (event.currentTarget as HTMLInputElement).files?.[0];
    if (file) read(file);
    (event.currentTarget as HTMLInputElement).value = '';
  }

  function dropped(event: DragEvent) {
    event.preventDefault();
    dropping = false;
    const file = event.dataTransfer?.files?.[0];
    if (file) read(file);
  }

  onMount(() => {
    const follow = () => (dark = scheme.matches);
    scheme.addEventListener('change', follow);
    load().then(() => (ready = true));
    const fonts = ['400 16px Inter', '600 16px Inter', '16px "Ancolia Mono"', '16px Excalifont'];
    Promise.all(fonts.map((font) => document.fonts.load(font))).catch((error) => console.error(error));
    return () => scheme.removeEventListener('change', follow);
  });
</script>

<svelte:window
  ondragover={(event) => {
    event.preventDefault();
    dropping = true;
  }}
  ondragleave={(event) => {
    if (!event.relatedTarget) dropping = false;
  }}
  ondrop={dropped}
/>

<input bind:this={input} type="file" accept=".cardinal,application/json" hidden onchange={picked} />

<div class={["app", { dropping }]}>
  <header>
    <span class="mark" aria-hidden="true">{@html dark ? markDark : markLight}</span>
    <span class="title">{project || 'Cardinal'}</span>
    {#if reader}
      <button class="open" onclick={() => input.click()}>
        {@html folderOpen}<span>{tr('phone.open_file')}</span>
      </button>
    {/if}
  </header>

  {#if reader && chosen}
    <div class="body">
      <nav>
        {#each [{ label: tr('shell.items.diagrams'), items: diagrams }, { label: tr('shell.items.documents'), items: documents }] as group (group.label)}
          {#if group.items.length}
            <h2>{group.label}</h2>
            <ul>
              {#each group.items as entry (entry.id)}
                <li>
                  <button class={{ selected: entry.id === selected }} aria-current={entry.id === selected} onclick={() => (selected = entry.id)}>
                    <span class="name">{entry.name}</span>
                    <span class="kind">{kindLabel(entry.kind)}</span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        {/each}
      </nav>
      <main>
        {#if chosen.kind === 'paper'}
          <DocumentView {reader} paper={chosen.id} {dark} />
        {:else}
          <DiagramView {reader} model={chosen.id} {dark} {sheet} />
        {/if}
      </main>
    </div>
  {:else}
    <main class="empty">
      <button class="primary" onclick={() => input.click()}>
        {@html folderOpen}<span>{tr('phone.open_file')}</span>
      </button>
      {#if failure}
        <p class="failure" role="alert">{failure}</p>
      {/if}
    </main>
  {/if}
  {#if reader && failure}
    <p class="toast" role="alert">{failure}</p>
  {/if}
</div>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .app.dropping {
    box-shadow: inset 0 0 0 2px var(--accent);
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
    height: 48px;
    padding: 0 8px 0 16px;
    padding-top: env(safe-area-inset-top);
    border-bottom: 1px solid var(--hairline);
    background: var(--chrome);
  }
  .mark {
    display: grid;
    width: 20px;
    height: 20px;
  }
  .mark :global(svg) {
    width: 100%;
    height: 100%;
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 600 14px/20px 'Geist', sans-serif;
  }
  button :global(svg) {
    width: 16px;
    height: 16px;
    flex: none;
  }
  .open,
  .primary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: var(--control);
    padding: 0 10px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius-control);
    background: var(--raised);
    font: 500 12.5px/16px 'Geist', sans-serif;
    cursor: pointer;
    transition: background-color 120ms ease, border-color 120ms ease;
  }
  .open:hover {
    border-color: var(--border-hover);
  }
  .primary {
    height: 36px;
    padding: 0 16px;
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
    font-size: 13px;
  }
  .primary:hover {
    background: var(--accent-hover);
    border-color: var(--accent-hover);
  }
  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  nav {
    flex: none;
    width: 248px;
    overflow: auto;
    padding: 8px;
    border-right: 1px solid var(--hairline);
    background: var(--panel);
  }
  h2 {
    margin: 12px 8px 4px;
    font: 400 11.5px/16px 'Geist', sans-serif;
    color: var(--text-faint);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li button {
    display: flex;
    flex-direction: column;
    justify-content: center;
    width: 100%;
    min-height: 44px;
    padding: 4px 8px;
    border: 0;
    border-radius: var(--radius-row);
    background: transparent;
    text-align: left;
    cursor: pointer;
    transition: background-color 120ms ease;
  }
  li button:hover {
    background: var(--recessed);
  }
  li button.selected {
    background: var(--accent-wash);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 500 13px/18px 'Geist', sans-serif;
  }
  .selected .name {
    color: var(--accent-text);
  }
  .kind {
    font: 400 11.5px/16px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  main {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
  }
  .empty {
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    padding: 24px;
  }
  .failure {
    max-width: 360px;
    margin: 0;
    text-align: center;
    color: var(--danger);
  }
  .toast {
    position: fixed;
    left: 50%;
    top: 60px;
    transform: translateX(-50%);
    max-width: min(480px, calc(100% - 32px));
    margin: 0;
    padding: 8px 12px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius-menu);
    background: var(--raised);
    color: var(--danger);
  }

  @media (max-width: 720px) {
    .body {
      flex-direction: column;
    }
    nav {
      display: flex;
      align-items: center;
      gap: 4px;
      width: auto;
      padding: 4px 8px;
      overflow-x: auto;
      scrollbar-width: none;
      border-right: 0;
      border-bottom: 1px solid var(--hairline);
    }
    h2 {
      display: none;
    }
    ul {
      display: flex;
      gap: 4px;
    }
    li button {
      width: max-content;
      max-width: 220px;
    }
    .open span {
      display: none;
    }
    .open {
      width: 44px;
      height: 44px;
      justify-content: center;
      padding: 0;
    }
  }
</style>
