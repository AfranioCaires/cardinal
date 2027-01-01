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
  let viewWidth = $state(0);
  const layoutWidth = $derived(columnWidth(zoom));
  const layoutHeight = $derived(pageTop(pages.length, zoom));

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
      zoom = fitZoom();
      scroller.scrollTo(0, 0);
    } catch (error) {
      failure = tr('paper.layout_failed', { error: String(error instanceof Error ? error.message : error) });
    } finally {
      busy = false;
    }
  }

  /** The column the pages sit in: as wide as the view, or wider when a page is, so a wide page scrolls from its left edge. */
  function columnWidth(scale: number): number {
    const widest = Math.max(0, ...pages.map((page) => page.w * scale));
    return Math.max(viewWidth, widest + GAP * 2);
  }

  /** Where page `index` starts, down the column, at `scale`. */
  function pageTop(index: number, scale: number): number {
    let top = GAP;
    for (let i = 0; i < index; i++) top += (pages[i]?.h ?? 0) * scale + GAP;
    return top;
  }

  /** Where page `index` starts, across the column, at `scale`: centred in it. */
  function pageLeft(index: number, scale: number): number {
    return (columnWidth(scale) - (pages[index]?.w ?? 0) * scale) / 2;
  }

  /** The scroll position the last zoom asked for, until the pages are drawn at the new size and it is applied. */
  let pending: { left: number; top: number } | null = null;

  /** Zooms by `factor`, keeping the point at `x`, `y` in the view (CSS pixels from its corner) where it is. */
  function zoomAt(factor: number, x: number, y: number) {
    if (!pages.length) return;
    const next = Math.min(Math.max(zoom * factor, MIN_ZOOM), MAX_ZOOM);
    const scrollLeft = pending?.left ?? scroller.scrollLeft;
    const scrollTop = pending?.top ?? scroller.scrollTop;
    const contentX = scrollLeft + x;
    const contentY = scrollTop + y;
    // The page nearest the point, and the point in that page's own units.
    let page = 0;
    let nearest = Infinity;
    pages.forEach((p, i) => {
      const top = pageTop(i, zoom);
      const distance = Math.max(top - contentY, contentY - (top + p.h * zoom), 0);
      if (distance < nearest) {
        nearest = distance;
        page = i;
      }
    });
    const pageX = (contentX - pageLeft(page, zoom)) / zoom;
    const pageY = (contentY - pageTop(page, zoom)) / zoom;
    zoom = next;
    const left = Math.max(pageLeft(page, next) + pageX * next - x, 0);
    const top = Math.max(pageTop(page, next) + pageY * next - y, 0);
    pending = { left, top };
    tick().then(() => {
      if (!pending) return;
      scroller.scrollTo(pending.left, pending.top);
      pending = null;
    });
  }

  /** The widest page across the view, never above 100%. */
  function fitZoom(): number {
    const widest = Math.max(...pages.map((page) => page.w), 1);
    return Math.min(Math.max((scroller.clientWidth - GAP * 2) / widest, MIN_ZOOM), 1);
  }

  function fit() {
    zoomAt(fitZoom() / zoom, scroller.clientWidth / 2, scroller.clientHeight / 2);
  }

  function onScroll() {
    const middle = scroller.scrollTop + scroller.clientHeight / 2;
    for (let i = 0; i < pages.length; i++) {
      if (middle < pageTop(i + 1, zoom)) {
        current = i + 1;
        return;
      }
    }
    current = pages.length;
  }

  onMount(() => {
    // The view's width without its scrollbar, which comes and goes with the column's height.
    const observer = new ResizeObserver(() => (viewWidth = scroller.clientWidth));
    observer.observe(scroller);
    if (scroller.firstElementChild) observer.observe(scroller.firstElementChild);
    const detach = attach(
      scroller,
      {
        pan: (dx, dy) => scroller.scrollBy(-dx, -dy),
        zoom: zoomAt,
      },
      (pointerType) => pointerType === 'touch',
    );
    return () => {
      observer.disconnect();
      detach();
    };
  });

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
    <div class="column" style:width="{layoutWidth}px" style:height="{layoutHeight}px">
      {#each pages as page, i (i)}
        <div
          class="page"
          style:left="{pageLeft(i, zoom)}px"
          style:top="{pageTop(i, zoom)}px"
          style:width="{page.w * zoom}px"
          style:height="{page.h * zoom}px"
        >
          {@html page.svg}
        </div>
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
    position: relative;
  }
  .page {
    position: absolute;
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
