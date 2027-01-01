<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import * as icons from './icons';
  import { tr } from '../i18n';

  let {
    title,
    onclose,
    onback,
    id,
    children,
  }: {
    title: string;
    /** Called once the sheet is down, after a tap outside it, on its close button or a pull down. */
    onclose: () => void;
    /** Shows a back button before the title. */
    onback?: () => void;
    id: string;
    children: Snippet;
  } = $props();

  /** How long the sheet takes to rise or go down, as the GPUI phone app's drawer. */
  const MOTION_MS = 260;
  /** A pull released further than this share of the sheet, or faster than this in pixels per millisecond, closes it. */
  const PULLED = 0.3;
  const FLING = 0.5;

  let sheet: HTMLDivElement;
  let up = $state(false);
  let closing = $state(false);
  let pull = $state(0);
  let grab: { y: number; last: number; at: number; speed: number } | null = null;

  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;

  /** Lowers the sheet, then tells the owner it is gone. */
  export function close() {
    if (closing) return;
    closing = true;
    up = false;
    pull = 0;
    setTimeout(onclose, reduced ? 0 : MOTION_MS);
  }

  function down(event: PointerEvent) {
    if (closing) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    grab = { y: event.clientY, last: event.clientY, at: event.timeStamp, speed: 0 };
  }

  function move(event: PointerEvent) {
    if (!grab) return;
    const elapsed = Math.max(event.timeStamp - grab.at, 1);
    grab.speed = (event.clientY - grab.last) / elapsed;
    grab.last = event.clientY;
    grab.at = event.timeStamp;
    pull = Math.max(0, event.clientY - grab.y);
  }

  function release() {
    if (!grab) return;
    const { speed } = grab;
    grab = null;
    if (pull > sheet.offsetHeight * PULLED || speed > FLING) close();
    else pull = 0;
  }

  onMount(() => {
    requestAnimationFrame(() => requestAnimationFrame(() => (up = true)));
  });
</script>

<div class={['layer', { reduced }]}>
  <!-- A tap outside the sheet closes it; the sheet's own close button is the control for it. -->
  <div class={['scrim', { up }]} role="presentation" onpointerdown={close}></div>
  <div
    class={['sheet', { up, pulling: pull > 0 }]}
    style:--pull="{pull}px"
    bind:this={sheet}
    role="dialog"
    aria-modal="true"
    aria-labelledby="{id}-title"
  >
    <div class="grip" role="presentation" onpointerdown={down} onpointermove={move} onpointerup={release} onpointercancel={release}>
      <span class="handle"></span>
      <div class={['header', { back: !!onback }]}>
        {#if onback}
          <button class="icon" aria-label={tr('phone.back')} title={tr('phone.back')} onclick={onback}>{@html icons.back}</button>
        {/if}
        <h2 id="{id}-title">{title}</h2>
        <button class="icon muted" aria-label={tr('phone.close')} title={tr('phone.close')} onclick={close}>{@html icons.close}</button>
      </div>
    </div>
    <div class="content">
      {@render children()}
    </div>
  </div>
</div>

<style>
  .layer {
    position: absolute;
    inset: 0;
    z-index: 10;
  }
  .scrim {
    position: absolute;
    inset: 0;
    background: rgb(0 0 0 / 0.32);
    opacity: 0;
    transition: opacity 260ms ease;
  }
  .scrim.up {
    opacity: 1;
  }
  .sheet {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    max-height: calc(100% - env(safe-area-inset-top) - 24px);
    display: flex;
    flex-direction: column;
    padding-bottom: calc(env(safe-area-inset-bottom) + 8px);
    background: var(--raised);
    border-radius: var(--radius-dialog) var(--radius-dialog) 0 0;
    box-shadow: var(--float-shadow);
    transform: translateY(100%);
    transition: transform 260ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  :global(:root[data-theme='dark']) .sheet {
    border-top: 1px solid var(--hairline-strong);
  }
  .sheet.up {
    transform: translateY(var(--pull));
  }
  .sheet.pulling {
    transition: none;
  }
  .reduced .sheet,
  .reduced .scrim {
    transition: none;
  }
  .grip {
    flex: none;
    touch-action: none;
  }
  .handle {
    display: block;
    width: 36px;
    height: 4px;
    margin: 6px auto 0;
    border-radius: 2px;
    background: var(--handle);
  }
  .header {
    height: 52px;
    display: flex;
    align-items: center;
    padding: 0 4px 0 16px;
  }
  .header.back {
    padding-left: 4px;
  }
  h2 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font: 600 17px/20px 'Geist', sans-serif;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .content {
    min-height: 0;
    overflow-y: auto;
  }
</style>
