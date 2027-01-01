<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Reader } from '../core';
  import * as icons from '../home/icons';
  import { tr } from '../i18n';

  /**
   * A document read on the phone, as the GPUI phone app shows it (crates/cardinal/src/phone/reader.rs): its pages as
   * they print, one under the other at the width of the screen, the page number shown while they scroll, a pinch or a
   * double tap to enlarge them.
   */
  let {
    reader,
    paper,
    title,
    dark,
    onback,
    onpresent,
  }: {
    reader: Reader;
    paper: string;
    title: string;
    dark: boolean;
    onback: () => void;
    /** Shows the project's presentation; absent when it has none. */
    onpresent?: () => void;
  } = $props();

  /** Side margin of the phone screens, and the gap between pages. */
  const MARGIN = 16;
  const GAP = 16;
  /** The most a pinch enlarges the pages, and what a double tap enlarges them to. */
  const MOST_ZOOM = 5;
  const DOUBLE_TAP_ZOOM = 2;
  /** Zoomed in by less than this, the pages go back to the width of the screen. */
  const ZOOM_SLOP = 1.05;
  /** How long the page number stays after the pages stop moving. */
  const PAGE_SHOWN_MS = 1200;
  /** Two taps closer than this in time and in pixels are a double tap. */
  const DOUBLE_TAP_MS = 300;
  const DOUBLE_TAP_SLOP = 24;

  interface Page {
    svg: string;
    w: number;
    h: number;
  }

  let scroller: HTMLDivElement;
  let pages: Page[] = $state([]);
  let failure = $state('');
  let busy = $state(true);
  let zoom = $state(1);
  let room = $state(0);
  let current = $state(1);
  let pageShown = $state(false);
  let menuOpen = $state(false);
  let exporting = $state(false);
  let hideTimer = 0;
  let laid = '';
  let lastTap: { at: number; x: number; y: number } | null = null;
  let pinch: { distance: number; zoom: number; x: number; y: number } | null = null;

  const shares = typeof navigator.canShare === 'function';
  const width = $derived(Math.max(room - 2 * MARGIN, 1) * zoom);
  const heights = $derived(pages.map((page) => (page.h * width) / page.w));
  const notice = $derived(failure || (busy || exporting ? tr('phone.laying_out') : ''));

  async function layOut(isDark: boolean) {
    busy = true;
    failure = '';
    await tick();
    // Let the notice paint before the layout holds the main thread.
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
    try {
      const today = new Date();
      const count = reader.lay_out(paper, isDark, today.getFullYear(), today.getMonth() + 1, today.getDate());
      const next: Page[] = [];
      for (let i = 0; i < count; i++) {
        const [w, h] = reader.page_size(i);
        next.push({ svg: reader.page(i) ?? '', w: w ?? 595, h: h ?? 842 });
      }
      pages = next;
    } catch (error) {
      failure = tr('paper.layout_failed', { error: error instanceof Error ? error.message : String(error) });
    } finally {
      busy = false;
    }
  }

  /** Sets the zoom to `next`, keeping what is under `x`, `y` (pixels from the pages' corner of the view) there. */
  function zoomTo(next: number, x: number, y: number) {
    const clamped = Math.min(Math.max(next, 1), MOST_ZOOM);
    const factor = clamped / zoom;
    const left = (scroller.scrollLeft + x) * factor - x;
    const top = (scroller.scrollTop + y) * factor - y;
    zoom = clamped;
    tick().then(() => scroller.scrollTo(Math.max(left, 0), Math.max(top, 0)));
  }

  function local(touch: { clientX: number; clientY: number }) {
    const box = scroller.getBoundingClientRect();
    return { x: touch.clientX - box.left, y: touch.clientY - box.top };
  }

  function touchStart(event: TouchEvent) {
    const [a, b] = event.touches;
    if (event.touches.length === 2 && a && b) {
      const at = local({ clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2 });
      pinch = { distance: Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), zoom, ...at };
    }
  }

  function touchMove(event: TouchEvent) {
    const [a, b] = event.touches;
    if (!pinch || event.touches.length !== 2 || !a || !b) return;
    event.preventDefault();
    const distance = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
    const at = local({ clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2 });
    zoomTo((pinch.zoom * distance) / Math.max(pinch.distance, 1), at.x, at.y);
    scroller.scrollBy(pinch.x - at.x, pinch.y - at.y);
    pinch = { ...pinch, x: at.x, y: at.y };
  }

  function touchEnd(event: TouchEvent) {
    if (event.touches.length >= 2 || !pinch) return;
    pinch = null;
    if (zoom < ZOOM_SLOP) zoomTo(1, 0, 0);
  }

  /** A double tap enlarges the pages around the finger, or shows them at the width of the screen again. */
  function tapped(event: PointerEvent) {
    const at = local(event);
    const double = lastTap && event.timeStamp - lastTap.at < DOUBLE_TAP_MS && Math.hypot(at.x - lastTap.x, at.y - lastTap.y) < DOUBLE_TAP_SLOP;
    lastTap = double ? null : { at: event.timeStamp, ...at };
    if (double) zoomTo(zoom > ZOOM_SLOP ? 1 : DOUBLE_TAP_ZOOM, at.x, at.y);
  }

  function scrolled() {
    const middle = scroller.scrollTop + scroller.clientHeight / 2;
    let top = MARGIN * zoom;
    current = pages.length;
    for (let i = 0; i < heights.length; i++) {
      top += (heights[i] ?? 0) + GAP * zoom;
      if (middle < top) {
        current = i + 1;
        break;
      }
    }
    pageShown = true;
    window.clearTimeout(hideTimer);
    hideTimer = window.setTimeout(() => (pageShown = false), PAGE_SHOWN_MS);
  }

  function today() {
    const date = new Date();
    return [date.getFullYear(), date.getMonth() + 1, date.getDate()] as const;
  }

  /** Writes the document as a PDF and hands it to the phone's share sheet, or downloads it. */
  async function exportPdf(share: boolean) {
    menuOpen = false;
    exporting = true;
    await tick();
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
    try {
      const bytes = reader.pdf(paper, ...today());
      const name = `${title}.pdf`;
      const file = new File([bytes], name, { type: 'application/pdf' });
      if (share && navigator.canShare?.({ files: [file] })) {
        await navigator.share({ files: [file], title });
      } else {
        const url = URL.createObjectURL(file);
        const link = document.createElement('a');
        link.href = url;
        link.download = name;
        link.click();
        setTimeout(() => URL.revokeObjectURL(url), 10_000);
      }
    } catch (error) {
      // Closing the share sheet without choosing is not a failure the reader shows.
      if (!(error instanceof DOMException && error.name === 'AbortError')) {
        console.error(error);
        failure = tr('phone.share_failed');
      }
    } finally {
      exporting = false;
    }
  }

  onMount(() => {
    // Turned on its side, the phone goes on showing the same part of the document.
    const observer = new ResizeObserver(() => {
      const next = scroller.clientWidth;
      if (room && next !== room && scroller.scrollHeight > 0) {
        const share = scroller.scrollTop / scroller.scrollHeight;
        room = next;
        tick().then(() => scroller.scrollTo(0, share * scroller.scrollHeight));
      } else {
        room = next;
      }
    });
    observer.observe(scroller);
    scroller.addEventListener('touchmove', touchMove, { passive: false });
    return () => {
      observer.disconnect();
      scroller.removeEventListener('touchmove', touchMove);
      window.clearTimeout(hideTimer);
    };
  });

  $effect(() => {
    const key = `${paper}/${dark}`;
    if (key !== laid) {
      laid = key;
      layOut(dark);
    }
  });
</script>

<div class="reader">
  <div class="top edge">
    <button class="icon back" aria-label={tr('phone.back')} title={tr('phone.back')} onclick={onback}>{@html icons.back}</button>
    <span class="name">{title}</span>
    <button
      class="icon bar"
      aria-label={tr('phone.more')}
      title={tr('phone.more')}
      aria-expanded={menuOpen}
      onclick={() => (menuOpen = !menuOpen)}
    >
      {@html icons.more}
    </button>
  </div>
  <div class="desk">
    <div
      class="pages"
      bind:this={scroller}
      onscroll={scrolled}
      ontouchstart={touchStart}
      ontouchend={touchEnd}
      ontouchcancel={touchEnd}
      onpointerup={tapped}
      role="document"
    >
      <div class="column" style:width="{room * zoom}px" style:padding="{MARGIN * zoom}px {MARGIN * zoom}px calc(env(safe-area-inset-bottom) + {MARGIN * zoom}px)" style:gap="{GAP * zoom}px">
        {#each pages as page, i (i)}
          <div class="page" style:width="{width}px" style:height="{heights[i]}px">
            {@html page.svg}
          </div>
        {/each}
      </div>
    </div>
    {#if notice}
      <p class={['pill', 'notice', { failure: !!failure }]} role={failure ? 'alert' : 'status'}>{notice}</p>
    {:else if pageShown && pages.length > 1}
      <p class="pill count mono">{current} / {pages.length}</p>
    {/if}
  </div>
  {#if menuOpen}
    <!-- A tap outside the menu closes it; the menu's items are its controls. -->
    <div class="scrim" role="presentation" onpointerdown={() => (menuOpen = false)}></div>
    <div class="menu" role="menu">
      {#if onpresent}
        <button
          role="menuitem"
          onclick={() => {
            menuOpen = false;
            onpresent?.();
          }}>{@html icons.play}<span>{tr('phone.present')}</span></button
        >
      {/if}
      {#if shares}
        <button role="menuitem" onclick={() => exportPdf(true)}>{@html icons.share}<span>{tr('phone.share')}</span></button>
      {/if}
      <button role="menuitem" onclick={() => exportPdf(false)}>{@html icons.download}<span>{tr('phone.export_pdf')}</span></button>
    </div>
  {/if}
</div>

<style>
  .reader {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding-top: env(safe-area-inset-top);
    background: var(--chrome);
  }
  .edge {
    border-bottom: 1px solid var(--hairline);
  }
  .desk {
    position: relative;
    flex: 1;
    min-height: 0;
    background: var(--recessed);
  }
  :global(:root[data-theme='dark']) .desk {
    background: var(--desk);
  }
  .pages {
    position: absolute;
    inset: 0;
    overflow: auto;
    overscroll-behavior: contain;
  }
  .column {
    display: flex;
    flex-direction: column;
  }
  .page {
    flex: none;
    background: #fff;
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.08), 0 0 0 1px rgb(0 0 0 / 0.05);
  }
  :global(:root[data-theme='dark']) .page {
    background: #111111;
  }
  .page :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .pill {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    margin: 0;
    height: 32px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    border-radius: 16px;
    background: var(--floating);
    box-shadow: var(--float-shadow);
    font: 400 13px/18px 'Geist', sans-serif;
    white-space: nowrap;
    pointer-events: none;
  }
  .notice {
    top: 24px;
    color: var(--text-muted);
  }
  .notice.failure {
    color: var(--danger);
    white-space: normal;
    max-width: calc(100% - 32px);
    height: auto;
    min-height: 32px;
  }
  .count {
    bottom: calc(env(safe-area-inset-bottom) + 8px);
    font-family: 'Ancolia Mono', ui-monospace, monospace;
    color: var(--text);
  }
  .scrim {
    position: absolute;
    inset: 0;
    z-index: 5;
  }
  .menu {
    position: absolute;
    z-index: 6;
    top: calc(env(safe-area-inset-top) + 50px);
    right: 12px;
    width: 232px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-menu);
    background: var(--floating);
    box-shadow: var(--float-shadow);
    animation: arrive 140ms ease-out;
  }
  .menu button {
    height: 44px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 8px;
    border-radius: var(--radius-row);
    font: 400 16px/20px 'Geist', sans-serif;
    color: var(--text);
    text-align: left;
  }
  .menu button:active {
    background: var(--hover);
  }
  .menu :global(svg) {
    width: 20px;
    height: 20px;
    flex: none;
    color: var(--text-muted);
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .menu {
      animation: none;
    }
  }
</style>
