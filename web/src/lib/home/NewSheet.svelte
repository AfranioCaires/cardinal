<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Shelf } from '../files/shelf.svelte';
  import { shortLabel, tr } from '../i18n';
  import FileSign from './FileSign.svelte';
  import * as icons from './icons';
  import Picture from './Picture.svelte';
  import Sheet from './Sheet.svelte';

  let {
    shelf,
    dark,
    onclose,
    oncreated,
  }: { shelf: Shelf; dark: boolean; onclose: () => void; oncreated: (id: number | null) => void } = $props();

  /**
   * The first example of each kind, as the GPUI phone app pictures its tiles: written from the desktop's templates
   * (crates/cardinal/src/templates.rs), the board of a retrospective for the whiteboard and the "Document" example
   * for documents.
   */
  const STARTERS = import.meta.glob<string>('./starters/*.cardinal', { query: '?raw', import: 'default', eager: true });

  function starter(name: string): string | undefined {
    return STARTERS[`./starters/${name}.cardinal`];
  }

  /** The kinds offered first, the ones that read well on a phone. */
  const KINDS = ['flowchart', 'system_design', 'mind_map', 'sequence', 'free', 'c4', 'state', 'bpmn', 'org_chart'];

  /** Every kind by its category, in the order of the desktop's start screen (crates/cardinal/src/kinds.rs). */
  const CATEGORIES: [string, string[]][] = [
    ['start.category.data', ['conceptual', 'logical', 'document']],
    ['start.category.uml', ['class', 'use_case', 'sequence', 'state']],
    ['start.category.architecture', ['system_design', 'network', 'c4']],
    ['start.category.screens', ['wireframe']],
    ['start.category.structure', ['org_chart', 'tree', 'mind_map']],
    ['start.category.process', ['flowchart', 'activity', 'dfd', 'event_storming', 'bpmn']],
    ['start.category.planning', ['wbs']],
    ['start.category.free', ['free', 'excalidraw']],
  ];

  let all = $state(false);
  function start(kind: string, name: string) {
    oncreated(shelf.create(kind, name));
  }
</script>

{#snippet tile(label: string, onpick: () => void, picture: Snippet)}
  <button class="tile" aria-label={label} onclick={onpick}>
    <span class="picture">{@render picture()}</span>
    <span class="label">{label}</span>
  </button>
{/snippet}

{#snippet kindTile(kind: string)}
  {const text = $derived(starter(kind))}
  {#snippet cover()}
    {#if text}
      <Picture {text} {dark} width={92} height={60} margin={4} />
    {/if}
  {/snippet}
  {@render tile(shortLabel(kind), () => start(kind, shortLabel(kind)), cover)}
{/snippet}

{#snippet documentCover()}
  {const text = $derived(starter('document'))}
  {#if text}
    <Picture {text} {dark} width={92} height={60} margin={4} />
  {:else}
    <FileSign kind="paper" />
  {/if}
{/snippet}

{#snippet slideCover()}
  <FileSign kind="presentation" width={64} />
{/snippet}

{#snippet gridCover()}
  <span class="glyph" aria-hidden="true">{@html icons.grid}</span>
{/snippet}

<Sheet
  id="new"
  title={all ? tr('phone.all_kinds') : tr('phone.new')}
  onback={all ? () => (all = false) : undefined}
  {onclose}
>
  <div class="sections">
    {#if all}
      {#each CATEGORIES as [label, kinds] (label)}
        <section>
          <h3>{tr(label)}</h3>
          <div class="tiles">
            {#each kinds as kind (kind)}
              {@render kindTile(kind)}
            {/each}
          </div>
        </section>
      {/each}
    {:else}
      <section>
        <h3>{tr('phone.diagrams')}</h3>
        <div class="tiles">
          {#each KINDS as kind (kind)}
            {@render kindTile(kind)}
          {/each}
        </div>
      </section>
      <section>
        <h3>{tr('phone.writing')}</h3>
        <div class="tiles">
          {@render tile(tr('phone.document'), () => start('paper', tr('paper.untitled')), documentCover)}
          {@render tile(tr('phone.presentation'), () => start('presentation', tr('slides.untitled')), slideCover)}
          {@render tile(tr('phone.all_kinds'), () => (all = true), gridCover)}
        </div>
      </section>
    {/if}
  </div>
</Sheet>

<style>
  .sections {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 0 16px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font: 400 13px/18px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .tile {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--text);
    border-radius: var(--radius-control);
  }
  .picture {
    width: 100%;
    height: 76px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-control);
    box-shadow: inset 0 0 0 1px var(--hairline-strong);
    background: var(--sheet);
    overflow: hidden;
    transition: background-color 120ms ease;
  }
  .tile:active .picture {
    background: var(--recessed);
  }
  .label {
    width: 100%;
    padding-bottom: 6px;
    text-align: center;
    font: 400 13px/18px 'Geist', sans-serif;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .glyph {
    color: var(--text-muted);
    display: grid;
  }
  .glyph :global(svg) {
    width: 24px;
    height: 24px;
  }
</style>
