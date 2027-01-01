<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Reader } from './core';
  import { attach } from './gestures';
  import { tr } from './i18n';
  import ZoomBar from './ZoomBar.svelte';

  let { reader, paper, dark }: { reader: Reader; paper: string; dark: boolean } = $props();

  /** CSS pixels per Typst point at 100%: a point is 1/72 inch and a pixel 1/96. */
  const PX_PER_PT = 96 / 72;
  const GAP = 24;
  const MIN_ZOOM = 0.25;
  const MAX_ZOOM = 8;

  interface Page {
    svg: string;
    w: number;
    h: number;
  }

  let scroller: HTMLDivElement;
  let pages: Page[] = $state([]);
  let zoom = $state(1);
  let busy = $state(false);
  let failure = $state('');
  let current = $state(1);
  let laid = '';

  async function layOut(id: string, isDark: boolean) {
    busy = true;
    failure = '';
    pages = [];
    await tick();
    // Let the label paint before the layout holds the main thread.
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
    try {
      const today = new Date();
      const count = reader.lay_out(id, isDark, today.getFullYear(), today.getMonth() + 1, today.getDate());
      const next: Page[] = [];
      for (let i = 0; i < count; i++) {
        const [w, h] = reader.page_size(i);
        next.push({ svg: reader.page(i) ?? '', w: (w ?? 595) * PX_PER_PT, h: (h ?? 842) * PX_PER_PT });
      }
      pages = next;
      const widest = Math.max(...next.map((page) => page.w), 1);
      zoom = Math.min(1, (scroller.clientWidth - GAP * 2) / widest);
      scroller.scrollTo(0, 0);
    } catch (error) {
      failure = tr('paper.layout_failed', { error: String(error instanceof Error ? error.message : error) });
    } finally {
      busy = false;
    }
  }

  function zoomAt(factor: number, x: number, y: number) {
    const next = Math.min(Math.max(zoom * factor, MIN_ZOOM), MAX_ZOOM);
    const applied = next / zoom;
    const left = (scroller.scrollLeft + x) * applied - x;
    const top = (scroller.scrollTop + y) * applied - y;
    zoom = next;
    tick().then(() => scroller.scrollTo(left, top));
  }

  function fit() {
    const widest = Math.max(...pages.map((page) => page.w), 1);
    zoom = Math.min(Math.max((scroller.clientWidth - GAP * 2) / widest, MIN_ZOOM), MAX_ZOOM);
  }

  function onScroll() {
    const middle = scroller.scrollTop + scroller.clientHeight / 2;
    let top = GAP * zoom;
    for (let i = 0; i < pages.length; i++) {
      top += (pages[i]?.h ?? 0) * zoom + GAP * zoom;
      if (middle < top) {
        current = i + 1;
        return;
      }
    }
    current = pages.length;
  }

  onMount(() =>
    attach(
      scroller,
      {
        pan: (dx, dy) => scroller.scrollBy(-dx, -dy),
        zoom: zoomAt,
      },
      (pointerType) => pointerType === 'touch',
    ),
  );

  $effect(() => {
    const key = `${paper}/${dark}`;
    if (key !== laid) {
      laid = key;
      layOut(paper, dark);
    }
  });
</script>

<div class="host">
  <div class="scroller" bind:this={scroller} onscroll={onScroll}>
    <div class="column" style:padding="{GAP * zoom}px" style:gap="{GAP * zoom}px">
      {#each pages as page, i (i)}
        <div class="page" style:width="{page.w * zoom}px" style:height="{page.h * zoom}px">{@html page.svg}</div>
      {/each}
    </div>
  </div>
  {#if busy}
    <p class="status">{tr('paper.laying_out')}</p>
  {:else if failure}
    <p class="status failure" role="alert">{failure}</p>
  {:else if pages.length}
    <p class="count">{tr('paper.page_of', { page: current, pages: pages.length })}</p>
    <ZoomBar {zoom} onzoom={(factor) => zoomAt(factor, scroller.clientWidth / 2, scroller.clientHeight / 2)} onfit={fit} />
  {/if}
</div>

<style>
  .host {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    background: var(--desk);
  }
  .scroller {
    position: absolute;
    inset: 0;
    overflow: auto;
    touch-action: none;
  }
  .column {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: max-content;
    min-width: 100%;
  }
  .page {
    flex: none;
    box-shadow: 0 0 0 1px var(--hairline-strong), 0 2px 8px rgb(0 0 0 / 0.06);
  }
  .page :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .status,
  .count {
    position: absolute;
    margin: 0;
    color: var(--text-muted);
  }
  .status {
    inset: 0;
    display: grid;
    place-items: center;
  }
  .failure {
    color: var(--danger);
    padding: 24px;
    text-align: center;
  }
  .count {
    left: 16px;
    bottom: max(16px, env(safe-area-inset-bottom));
    padding: 4px 10px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius-row);
    background: var(--raised);
    font: 400 12px/20px 'Geist', sans-serif;
  }
</style>
