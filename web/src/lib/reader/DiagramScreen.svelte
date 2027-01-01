<script lang="ts">
  import { themeOf, type Reader } from '../core';
  import DiagramView from '../DiagramView.svelte';
  import * as icons from '../home/icons';
  import { tr } from '../i18n';

  /** A diagram of the list, shown to look at until the board editor takes this screen's place. */
  let { reader, model, title, dark, onback }: { reader: Reader; model: string; title: string; dark: boolean; onback: () => void } =
    $props();

  const sheet = $derived(themeOf(dark).sheet);
</script>

<div class="diagram">
  <div class="top edge">
    <button class="icon back" aria-label={tr('phone.back')} title={tr('phone.back')} onclick={onback}>{@html icons.back}</button>
    <span class="name">{title}</span>
  </div>
  <DiagramView {reader} {model} {dark} {sheet} />
</div>

<style>
  .diagram {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-top: env(safe-area-inset-top);
    background: var(--chrome);
  }
  .edge {
    border-bottom: 1px solid var(--hairline);
  }
</style>
