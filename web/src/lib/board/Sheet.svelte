<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { tr } from '../i18n';

  // A sheet over the canvas that behaves as Vaul's drawer, as the phone app's sheets do
  // (crates/cardinal/src/phone/sheet.rs): it rises on Vaul's curve, a finger pulls it from anywhere on it, a fling or a
  // long pull closes it, and its content scrolls first when it can.
  let {
    title,
    kind = null,
    rests,
    onclose,
    onshown,
    children,
  }: {
    title: string;
    kind?: string | null;
    /** The heights the sheet rests at, lowest first; `0` for one rest at the height of its content. */
    rests: number[];
    onclose: () => void;
    /** How far open the sheet is, from 0 to 1, as it moves: the page behind follows it. */
    onshown?: (open: number) => void;
    children: Snippet;
  } = $props();

  /** Vaul's curve and duration. */
  const CURVE = 'cubic-bezier(0.32, 0.72, 0, 1)';
  const DURATION = 500;
  /** A release faster than this, in pixels per millisecond, closes the sheet; past this share of its height too. */
  const FLING = 0.4;
  const PULLED_OUT = 0.25;
  /** A release faster than this skips to the end it heads for; under this share of the window a fling takes the
   * next height instead of the nearest. */
  const SKIP = 2;
  const SHORT_PULL = 0.4;
  /** Travel below which a touch is a tap. */
  const SLOP = 6;

  let sheet: HTMLDivElement;
  let content: HTMLDivElement;
  let natural = $state(0);
  let level = $state(0);
  let pulled = $state(0);
  let gliding = $state(true);
  let risen = $state(false);
  let leaving = false;

  const heights = $derived(rests.length === 1 && rests[0] === 0 ? [natural] : rests);
  const rest = $derived(heights[Math.min(level, heights.length - 1)] ?? 0);
  const shown = $derived(risen && !leaving ? Math.max(rest - pulled, 0) : 0);

  /** How dark the canvas gets: as the sheet opens, or for a sheet of two heights as it climbs from the lower one. */
  const darkened = $derived.by(() => {
    if (heights.length > 1) {
      const [half, full] = [heights[0], heights[heights.length - 1]];
      return Math.min(Math.max((shown - half) / Math.max(full - half, 1), 0), 1);
    }
    return rest ? Math.min(shown / rest, 1) : 0;
  });

  $effect(() => {
    const open = rest > 0 ? Math.min(shown / rest, 1) : 0;
    onshown?.(open);
  });

  function close() {
    if (leaving) return;
    leaving = true;
    gliding = true;
    pulled = rest;
    onshown?.(0);
    setTimeout(onclose, DURATION);
  }

  onMount(() => {
    natural = content.scrollHeight + (sheet.offsetHeight - content.offsetHeight);
    requestAnimationFrame(() => requestAnimationFrame(() => (risen = true)));
    const observer = new ResizeObserver(() => {
      natural = Math.min(content.scrollHeight + (sheet.offsetHeight - content.offsetHeight), innerHeight - 8);
    });
    observer.observe(content.firstElementChild ?? content);
    sheet.addEventListener('click', click, true);
    return () => {
      observer.disconnect();
      sheet.removeEventListener('click', click, true);
    };
  });

  type Moves = 'undecided' | 'sheet' | 'content';
  let finger: { id: number; y: number; last: number; at: number; moves: Moves; travel: number } | null = null;

  /** Set by a pull, so the click the browser sends when it lifts does not press what it lifted over. */
  let pulledOver = false;

  function down(event: PointerEvent) {
    if (leaving || finger) return;
    pulledOver = false;
    finger = { id: event.pointerId, y: event.clientY, last: event.clientY, at: performance.now(), moves: 'undecided', travel: 0 };
  }

  function move(event: PointerEvent) {
    if (!finger || event.pointerId !== finger.id) return;
    const dy = event.clientY - finger.last;
    finger.last = event.clientY;
    finger.travel = Math.max(finger.travel, Math.abs(event.clientY - finger.y));
    if (finger.moves === 'undecided') {
      if (finger.travel < SLOP) return;
      const onContent = content.contains(event.target as Node) && content.scrollHeight > content.clientHeight;
      const atTop = content.scrollTop <= 0;
      const tallest = level >= heights.length - 1;
      const scrolls = onContent && ((dy < 0 && tallest) || (dy > 0 && !atTop));
      finger.moves = scrolls ? 'content' : 'sheet';
      finger.y = event.clientY - dy;
      sheet.setPointerCapture(event.pointerId);
      gliding = false;
    }
    if (finger.moves === 'content') {
      content.scrollTop -= dy;
      return;
    }
    const down = event.clientY - finger.y;
    // Pulled up past its tallest height the sheet gives a little, as Vaul's does.
    const tallest = heights[heights.length - 1] ?? rest;
    const room = tallest - rest;
    pulled = down >= 0 || -down <= room ? down : -(room + Math.sqrt(-down - room) * 2);
    finger.at = finger.moves === 'sheet' ? finger.at : performance.now();
  }

  function up(event: PointerEvent) {
    if (!finger || event.pointerId !== finger.id) return;
    const held = Math.max(performance.now() - finger.at, 1);
    const moved = event.clientY - finger.y;
    const moves = finger.moves;
    finger = null;
    pulledOver = moves !== 'undecided';
    if (moves !== 'sheet') return;
    gliding = true;
    const velocity = moved / held;
    const height = rest - moved;
    pulled = 0;
    if (heights.length < 2) {
      if (moved > 0 && (velocity > FLING || moved / rest >= PULLED_OUT)) close();
      return;
    }
    const [half, full] = [heights[0], heights[heights.length - 1]];
    const isFull = level > 0;
    const goingDown = moved > 0;
    if (Math.abs(velocity) > SKIP) {
      if (goingDown) close();
      else level = heights.length - 1;
      return;
    }
    if (Math.abs(velocity) > FLING && Math.abs(moved) < innerHeight * SHORT_PULL) {
      if (goingDown && !isFull) close();
      else level = goingDown ? 0 : heights.length - 1;
      return;
    }
    if (height < half / 2) close();
    else level = Math.abs(height - half) < Math.abs(height - full) ? 0 : heights.length - 1;
  }

  /** A tap that ended a pull does not press what it lifted over. */
  function click(event: MouseEvent) {
    if (!pulledOver) return;
    event.stopPropagation();
    event.preventDefault();
  }

  /** The grip toggles the two heights. */
  function toggle() {
    if (heights.length > 1) level = level > 0 ? 0 : heights.length - 1;
  }
</script>

<div class="scrim" class:passes={heights.length > 1 && level === 0} style:opacity={darkened} onpointerdown={close}></div>
<div
  class="sheet"
  bind:this={sheet}
  style:height="{heights.length > 1 ? Math.max(shown, 0) : undefined}px"
  style:transform={heights.length > 1 ? undefined : `translateY(${(natural || rest) - shown}px)`}
  style:transition={gliding ? `height ${DURATION}ms ${CURVE}, transform ${DURATION}ms ${CURVE}` : 'none'}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  role="dialog"
  aria-label={title}
>
  <button class="grip" aria-label={tr('phone.props_height')} onclick={toggle}><span></span></button>
  <header>
    <h2>{title}{#if kind}<small>· {kind}</small>{/if}</h2>
    <button class="close" aria-label={tr('phone.close')} onclick={close}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12" /></svg>
    </button>
  </header>
  <div class="content" bind:this={content}>
    <div>{@render children()}</div>
  </div>
</div>

<style>
  .scrim {
    position: absolute;
    inset: 0;
    z-index: 20;
    background: rgb(0 0 0 / var(--scrim));
    transition: opacity 500ms cubic-bezier(0.32, 0.72, 0, 1);
  }
  .scrim.passes {
    pointer-events: none;
  }
  .sheet {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 21;
    display: flex;
    flex-direction: column;
    max-height: calc(100% - env(safe-area-inset-top) - 8px);
    padding-bottom: env(safe-area-inset-bottom);
    border-radius: 14px 14px 0 0;
    background: var(--raised);
    box-shadow: var(--sheet-shadow);
    touch-action: none;
    user-select: none;
    overflow: hidden;
  }
  /* The sheet's own colour runs on under it while it is pulled up past its height. */
  .sheet::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    top: 100%;
    height: 48px;
    background: var(--raised);
  }
  .grip {
    flex: none;
    align-self: center;
    display: grid;
    justify-items: center;
    align-content: start;
    position: relative;
    z-index: 1;
    width: 96px;
    height: 24px;
    margin: 0 0 -13px;
    padding: 6px 0 0;
    border: 0;
    background: transparent;
  }
  .grip span {
    width: 36px;
    height: 5px;
    border-radius: 3px;
    background: var(--grab);
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    height: 52px;
    padding: 0 4px 0 16px;
  }
  h2 {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 600 17px/22px var(--phone-font);
  }
  small {
    margin-left: 4px;
    font: 400 13px/18px var(--phone-font);
    color: var(--text-muted);
  }
  .close {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
  }
  .close svg {
    width: 22px;
    height: 22px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
  }
</style>
