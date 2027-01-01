<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Reader } from '../core';
  import * as icons from '../home/icons';
  import { tr } from '../i18n';

  /**
   * A presentation shown on the phone, as the GPUI phone app shows it (crates/cardinal/src/phone/presenting.rs): one
   * slide at a time over black, fitted to the screen, turned by a swipe that follows the finger, its controls a tap away.
   */
  let { reader, presentation, dark, onclose }: { reader: Reader; presentation: string; dark: boolean; onclose: () => void } =
    $props();

  /** How long a slide takes to slide into place, and the controls to fade. */
  const TURN_MS = 350;
  /** A release with the slide moved further than this share of the screen turns it. */
  const TURNED = 0.25;
  /** A release faster than this, in pixels per millisecond, turns the slide however short the swipe. */
  const FLING = 0.4;
  /** A hold that moves less than this, in pixels, is a tap. */
  const TAP_SLOP = 10;
  /** How long the controls show when the slides open, so their way out is seen before they leave. */
  const FIRST_SHOWN_MS = 3000;
  /** How much of a swipe past the first or the last slide the slide follows. */
  const PAST_END = 0.3;

  interface Slide {
    svg: string;
    w: number;
    h: number;
  }

  let stage: HTMLDivElement;
  let slides: Slide[] = $state([]);
  let failure = $state('');
  let index = $state(0);
  let offset = $state(0);
  let gliding = $state(false);
  let controls = $state(true);
  let size = $state({ w: 0, h: 0 });
  let laid = '';
  let firstTimer = 0;
  let swipe: { x: number; y: number; last: number; at: number; velocity: number; moved: boolean } | null = null;

  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;

  async function layOut(isDark: boolean) {
    failure = '';
    await tick();
    await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
    try {
      const today = new Date();
      const count = reader.present(presentation, isDark, today.getFullYear(), today.getMonth() + 1, today.getDate());
      const next: Slide[] = [];
      for (let i = 0; i < count; i++) {
        const [w, h] = reader.page_size(i);
        next.push({ svg: reader.page(i) ?? '', w: w ?? 960, h: h ?? 540 });
      }
      slides = next;
      index = Math.min(index, Math.max(slides.length - 1, 0));
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
  }

  function fitted(slide: Slide) {
    const scale = Math.min(size.w / slide.w, size.h / slide.h);
    return { w: slide.w * scale, h: slide.h * scale };
  }

  /** Turns `step` slides, gliding in from where the slide in view is; stays when there is none that way. */
  function turn(step: number) {
    const next = index + step;
    gliding = !reduced;
    if (next < 0 || next >= slides.length) {
      offset = 0;
      return;
    }
    index = next;
    offset = offset + step * size.w;
    requestAnimationFrame(() => requestAnimationFrame(() => (offset = 0)));
  }

  function toggleControls() {
    window.clearTimeout(firstTimer);
    controls = !controls;
  }

  function down(event: PointerEvent) {
    if (event.button > 0) return;
    stage.setPointerCapture(event.pointerId);
    gliding = false;
    swipe = { x: event.clientX - offset, y: event.clientY, last: event.clientX, at: event.timeStamp, velocity: 0, moved: false };
  }

  function move(event: PointerEvent) {
    if (!swipe) return;
    const elapsed = Math.max(event.timeStamp - swipe.at, 1);
    swipe.velocity = (event.clientX - swipe.last) / elapsed;
    swipe.last = event.clientX;
    swipe.at = event.timeStamp;
    const moved = event.clientX - swipe.x;
    if (Math.abs(moved) > TAP_SLOP || Math.abs(event.clientY - swipe.y) > TAP_SLOP) swipe.moved = true;
    const pastEnd = (moved > 0 && index === 0) || (moved < 0 && index >= slides.length - 1);
    offset = pastEnd ? moved * PAST_END : moved;
  }

  function up() {
    if (!swipe) return;
    const { moved, velocity } = swipe;
    swipe = null;
    if (!moved) {
      offset = 0;
      toggleControls();
      return;
    }
    const step = offset < -size.w * TURNED || velocity < -FLING ? 1 : offset > size.w * TURNED || velocity > FLING ? -1 : 0;
    if (step) turn(step);
    else {
      gliding = !reduced;
      offset = 0;
    }
  }

  onMount(() => {
    const observer = new ResizeObserver(([entry]) => {
      if (entry) size = { w: entry.contentRect.width, h: entry.contentRect.height };
    });
    observer.observe(stage);
    firstTimer = window.setTimeout(() => (controls = false), FIRST_SHOWN_MS);
    return () => {
      observer.disconnect();
      window.clearTimeout(firstTimer);
    };
  });

  $effect(() => {
    const key = `${presentation}/${dark}`;
    if (key !== laid) {
      laid = key;
      layOut(dark);
    }
  });
</script>

<div class={['presenting', { reduced }]}>
  <div
    class="stage"
    bind:this={stage}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    role="presentation"
  >
    {#each slides as slide, i (i)}
      {#if Math.abs(i - index) <= 1}
        {const box = $derived(fitted(slide))}
        <div class={['slot', { gliding }]} style:transform="translateX({(i - index) * size.w + offset}px)">
          <div class="slide" style:width="{box.w}px" style:height="{box.h}px">{@html slide.svg}</div>
        </div>
      {/if}
    {/each}
  </div>
  {#if failure || !slides.length}
    <p class="notice" role={failure ? 'alert' : 'status'}>{failure || tr('phone.laying_out')}</p>
  {/if}
  <div class={['controls', { shown: controls || !!failure }]}>
    <button class="glass close" aria-label={tr('phone.close')} title={tr('phone.close')} onclick={onclose}>{@html icons.close}</button>
    {#if slides.length}
      <span class="glass count mono">{index + 1} / {slides.length}</span>
    {/if}
    {#if slides.length > 1}
      <div class="glass arrows">
        <button aria-label={tr('phone.back')} onclick={() => turn(-1)}>{@html icons.back}</button>
        <button aria-label={tr('slides.presenter.next')} onclick={() => turn(1)}>{@html icons.forward}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .presenting {
    position: relative;
    height: 100%;
    overflow: hidden;
    background: #000;
    color: #f5f5f5;
  }
  .stage {
    position: absolute;
    inset: 0 env(safe-area-inset-right) 0 env(safe-area-inset-left);
    touch-action: none;
  }
  .slot {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
  }
  .slot.gliding {
    transition: transform 350ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .slide :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
  }
  .notice {
    position: absolute;
    top: 24px;
    left: 50%;
    transform: translateX(-50%);
    margin: 0;
    padding: 6px 12px;
    border-radius: 16px;
    background: rgb(38 38 38 / 0.92);
    font: 400 13px/18px 'Geist', sans-serif;
    max-width: calc(100% - 32px);
  }
  .controls {
    position: absolute;
    inset: 0;
    pointer-events: none;
    opacity: 0;
    transition: opacity 200ms ease;
  }
  .controls.shown {
    opacity: 1;
  }
  .controls.shown > * {
    pointer-events: auto;
  }
  .reduced .controls,
  .reduced .slot.gliding {
    transition: none;
  }
  .glass {
    position: absolute;
    height: 44px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 22px;
    background: rgb(38 38 38 / 0.92);
    box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.12);
    color: #f5f5f5;
  }
  .glass :global(svg) {
    width: 22px;
    height: 22px;
  }
  .close {
    top: max(env(safe-area-inset-top), 24px);
    left: 20px;
    width: 44px;
    color: #f5f5f5;
  }
  .count {
    top: max(env(safe-area-inset-top), 24px);
    right: 12px;
    min-width: 58px;
    padding: 0 4px;
    font: 400 13px/18px 'Ancolia Mono', ui-monospace, monospace;
  }
  .arrows {
    bottom: max(env(safe-area-inset-bottom), 24px);
    left: 50%;
    transform: translateX(-50%);
    width: 100px;
  }
  .arrows button {
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    color: #f5f5f5;
  }
  .arrows :global(svg) {
    width: 24px;
    height: 24px;
  }
</style>
