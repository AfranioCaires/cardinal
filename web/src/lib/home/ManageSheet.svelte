<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { Shelf } from '../files/shelf.svelte';
  import { tr } from '../i18n';
  import * as icons from './icons';
  import Sheet from './Sheet.svelte';

  let { shelf, id, onclose }: { shelf: Shelf; id: number; onclose: () => void } = $props();

  let step: 'actions' | 'rename' | 'delete' = $state('actions');
  let name = $state('');
  let field: HTMLInputElement | undefined = $state();
  let sheet: Sheet;
  /** The name the file had when the sheet opened, kept while the sheet goes down after a rename. */
  const title = untrack(() => shelf.find(id)?.title ?? '');

  async function startRename() {
    name = title;
    step = 'rename';
    await tick();
    field?.focus();
    field?.select();
  }

  function finishRename() {
    shelf.rename(id, name);
    sheet.close();
  }

  function duplicate() {
    shelf.duplicate(id);
    sheet.close();
  }

  function remove() {
    shelf.remove(id);
    sheet.close();
  }
</script>

<Sheet bind:this={sheet} id="manage" {title} {onclose}>
  {#if step === 'actions'}
    <div class="actions">
      <button class="action" onclick={startRename}>{@html icons.pencil}<span>{tr('phone.rename')}</span></button>
      <button class="action" onclick={duplicate}>{@html icons.copy}<span>{tr('phone.duplicate')}</span></button>
      <hr />
      <button class="action danger" onclick={() => (step = 'delete')}>{@html icons.trash}<span>{tr('phone.delete')}</span></button>
    </div>
  {:else if step === 'rename'}
    <form
      class="step"
      onsubmit={(event) => {
        event.preventDefault();
        finishRename();
      }}
    >
      <input bind:this={field} bind:value={name} aria-label={tr('phone.rename')} enterkeyhint="done" autocomplete="off" />
      <button class="button primary" type="submit">{tr('phone.done')}</button>
    </form>
  {:else}
    <div class="step">
      <p>{tr('phone.delete_detail')}</p>
      <div class="pair">
        <button class="button secondary" onclick={() => sheet.close()}>{tr('phone.cancel')}</button>
        <button class="button danger" onclick={remove}>{tr('phone.delete')}</button>
      </div>
    </div>
  {/if}
</Sheet>

<style>
  .actions {
    display: flex;
    flex-direction: column;
  }
  .action {
    height: 52px;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 16px;
    font: 400 16px/22px 'Geist', sans-serif;
    color: var(--text);
    text-align: left;
    transition: background-color 120ms ease;
  }
  .action:active {
    background: var(--hover);
  }
  .action :global(svg) {
    width: 20px;
    height: 20px;
    flex: none;
    color: var(--text-muted);
  }
  .action.danger,
  .action.danger :global(svg) {
    color: var(--danger);
  }
  hr {
    margin: 4px 16px;
    border: 0;
    height: 1px;
    background: var(--hairline);
  }
  .step {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 16px;
  }
  input {
    height: 44px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-control);
    background: var(--recessed);
    color: var(--text);
    font: 400 16px/22px 'Geist', sans-serif;
    outline: none;
  }
  input:focus {
    box-shadow: 0 0 0 1px var(--accent), 0 0 0 3px var(--accent-wash);
  }
  p {
    margin: 0;
    font: 400 15px/22px 'Geist', sans-serif;
    color: var(--text-muted);
  }
  .pair {
    display: flex;
    gap: 8px;
  }
  .pair .button {
    flex: 1;
  }
</style>
