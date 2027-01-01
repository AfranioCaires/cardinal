<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { Shape } from '../core';
  import { themeOf } from '../core';
  import { tr } from '../i18n';
  import { Images, paint, type View } from '../painter';
  import type { Editor, Field, Held, Offered, Overlay, Properties as Props } from './board';
  import { icons } from './icons';
  import Properties from './Properties.svelte';
  import Sheet from './Sheet.svelte';

  // The phone canvas (crates/cardinal/src/phone/board.rs and toolbar.rs) over the Rust core: the core decides what a
  // touch does, this paints the diagram and the controls over it.
  let { editor, dark, onclose }: { editor: Editor; dark: boolean; onclose: () => void } = $props();

  /** A control a finger taps, and the bar on top: a control and a gap. */
  const TAP = 44;
  const BAR = TAP + 8;
  /** The floating bar of tools: its height, and the least room under it. */
  const DOCK = 60;
  const DOCK_LIFT = 8;
  const LEAST_LIFT = 16;
  /** The bar over the keyboard while typing. */
  const ROW = 52;
  /** How long a finger rests before a shape's actions open, how far it may drift meanwhile. */
  const HOLD_DELAY = 500;
  const HOLD_SLOP = 8;
  /** The sheet of properties rests at this height over the home indicator, or at half the window. */
  const HALF = 380;
  /** The selection ring: its corners and line; a handle's side and corners. */
  const RING_RADIUS = 11;
  const RING_LINE = 1.5;
  const HANDLE = 13.5;
  const HANDLE_RADIUS = 3;
  /** The least width of a shape in the sheet: four across a phone. */
  const CELL = 84;
  /** How long the zoom stays shown after a pinch. */
  const ZOOM_SHOWN = 1000;

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let probe: HTMLDivElement;
  let textarea: HTMLTextAreaElement | undefined = $state();
  let size = $state({ w: 0, h: 0 });
  let insets = $state({ top: 0, bottom: 0 });
  let overlay: Overlay | null = $state(null);
  let sheet: 'shapes' | 'props' | 'held' | null = $state(null);
  let props: Props | null = $state(null);
  let held: Held | null = $state(null);
  let offered: Offered[] = $state([]);
  let field: Field | null = $state(null);
  let typed = $state('');
  let behind = $state(0);
  let zoomShown = $state(false);
  let frame = 0;

  const theme = $derived(themeOf(dark));
  const writing = $derived(field !== null);
  const covered = $derived({
    top: insets.top + BAR,
    bottom: insets.bottom + (writing ? ROW : DOCK + Math.max(DOCK_LIFT, LEAST_LIFT - insets.bottom)),
  });
  const propsRests = $derived.by(() => {
    const full = size.h - insets.top - 8;
    const half = Math.min(HALF, (size.h - insets.bottom) * 0.5) + insets.bottom;
    return [Math.min(half, full), full];
  });
  const across = $derived.by(() => {
    const context = document.createElement('canvas').getContext('2d');
    if (!context) return 4;
    context.font = '400 13px Inter';
    const longest = offered
      .flatMap((shape) => shape.label.split(/\s+/))
      .reduce((most, word) => Math.max(most, context.measureText(word).width + 4), CELL);
    return Math.max(Math.floor((size.w - 32) / longest), 1);
  });

  const images = new Images(
    (key) => editor.image(key) ?? undefined,
    () => redraw(),
  );

  function refresh() {
    overlay = JSON.parse(editor.overlay());
    if (sheet === 'props') props = JSON.parse(editor.properties(dark));
    redraw();
  }

  function redraw() {
    if (!frame) frame = requestAnimationFrame(draw);
  }

  function draw() {
    frame = 0;
    const ratio = window.devicePixelRatio || 1;
    const { w, h } = size;
    if (!w || !h) return;
    const width = Math.round(w * ratio);
    const height = Math.round(h * ratio);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.fillStyle = theme.sheet;
    ctx.fillRect(0, 0, w, h);
    const [ox, oy, zoom] = editor.view();
    const view: View = { ox, oy, zoom };
    dots(ctx, view);
    const shapes: Shape[] = JSON.parse(editor.scene(dark));
    paint(ctx, shapes, view, images);
    if (overlay) marks(ctx, overlay);
  }

  /** The dot grid of the canvas: every 20 units, doubled while the dots would be under 12 pixels apart. */
  function dots(ctx: CanvasRenderingContext2D, view: View) {
    let step = 20;
    while (step * view.zoom < 12) step *= 2;
    const gap = step * view.zoom;
    const x0 = (((view.ox % gap) + gap) % gap);
    const y0 = (((view.oy % gap) + gap) % gap);
    ctx.fillStyle = dark ? '#2a2a2a' : '#d4d4d4';
    ctx.beginPath();
    for (let x = x0; x < size.w; x += gap) {
      for (let y = y0; y < size.h; y += gap) {
        ctx.moveTo(x + 0.75, y);
        ctx.arc(x, y, 0.75, 0, Math.PI * 2);
      }
    }
    ctx.fill();
  }

  /** The rings, handles and the line being drawn over the diagram. */
  function marks(ctx: CanvasRenderingContext2D, over: Overlay) {
    const accent = theme.accent;
    ctx.setLineDash([]);
    if (over.field) {
      const [x, y, w, h] = over.field;
      ctx.fillStyle = dark ? 'rgba(255, 92, 114, 0.14)' : 'rgba(196, 30, 58, 0.10)';
      ctx.fillRect(x, y, w, h);
    }
    const ring = (r: { x: number; y: number; w: number; h: number; turn: number }) => {
      ctx.save();
      ctx.translate(r.x + r.w / 2, r.y + r.h / 2);
      ctx.rotate((r.turn * Math.PI) / 180);
      ctx.beginPath();
      ctx.roundRect(-r.w / 2, -r.h / 2, r.w, r.h, Math.min(RING_RADIUS, r.w / 2, r.h / 2));
      ctx.strokeStyle = accent;
      ctx.lineWidth = RING_LINE;
      ctx.stroke();
      ctx.restore();
    };
    over.rings.forEach(ring);
    for (const points of over.lines) {
      if (points.length < 4) continue;
      ctx.beginPath();
      ctx.moveTo(points[0], points[1]);
      for (let i = 2; i + 1 < points.length; i += 2) ctx.lineTo(points[i], points[i + 1]);
      ctx.strokeStyle = accent;
      ctx.lineWidth = RING_LINE * 2.4;
      ctx.stroke();
    }
    for (const head of over.heads) {
      const points = head.points;
      if (points.length < 4) continue;
      ctx.beginPath();
      ctx.moveTo(points[0], points[1]);
      for (let i = 2; i + 1 < points.length; i += 2) ctx.lineTo(points[i], points[i + 1]);
      if (head.closed) {
        ctx.closePath();
        ctx.fillStyle = accent;
        ctx.fill();
      }
      ctx.strokeStyle = accent;
      ctx.lineWidth = RING_LINE;
      ctx.stroke();
    }
    for (const [x, y] of over.grips) {
      ctx.beginPath();
      ctx.roundRect(x - HANDLE / 2 + RING_LINE / 2, y - HANDLE / 2 + RING_LINE / 2, HANDLE - RING_LINE, HANDLE - RING_LINE, HANDLE_RADIUS);
      ctx.fillStyle = theme.sheet;
      ctx.fill();
      ctx.strokeStyle = accent;
      ctx.lineWidth = RING_LINE;
      ctx.stroke();
    }
    if (over.newLine) {
      const { from, to } = over.newLine;
      ctx.beginPath();
      ctx.moveTo(from[0], from[1]);
      ctx.lineTo(to[0], to[1]);
      ctx.setLineDash([6, 4]);
      ctx.strokeStyle = accent;
      ctx.lineWidth = 2;
      ctx.stroke();
      ctx.setLineDash([]);
      if (over.newLine.ring) ring(over.newLine.ring);
    }
  }

  /** An icon's mark as SVG path data. */
  function pathOf(mark: Offered['marks'][number]): string {
    const points: string[] = [];
    for (let i = 0; i + 1 < mark.points.length; i += 2) points.push(`${mark.points[i]} ${mark.points[i + 1]}`);
    return `M${points.join('L')}${mark.closed ? 'Z' : ''}`;
  }

  function place() {
    editor.set_room(size.w, size.h, covered.top, covered.bottom);
    refresh();
  }

  // Touch: one finger goes to the core, two pinch the view. A finger resting on a shape opens its actions.
  const fingers = new Map<number, { x: number; y: number; from: { x: number; y: number } }>();
  let pinch: { distance: number; x: number; y: number } | null = null;
  let holdTimer = 0;
  let zoomTimer = 0;

  const local = (event: { clientX: number; clientY: number }) => {
    const box = canvas.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  };

  const twoFingers = () => {
    const [a, b] = [...fingers.values()];
    if (!a || !b) return null;
    return { distance: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  };

  function stopHold() {
    clearTimeout(holdTimer);
    holdTimer = 0;
  }

  function showZoom() {
    zoomShown = true;
    clearTimeout(zoomTimer);
    zoomTimer = window.setTimeout(() => (zoomShown = false), ZOOM_SHOWN);
  }

  function pointerDown(event: PointerEvent) {
    if (event.pointerType === 'mouse' && event.button !== 0) return;
    const at = local(event);
    canvas.setPointerCapture(event.pointerId);
    fingers.set(event.pointerId, { ...at, from: at });
    if (field) {
      finishWriting();
      return;
    }
    if (fingers.size === 1) {
      editor.down(at.x, at.y);
      if (editor.holds(at.x, at.y)) {
        holdTimer = window.setTimeout(() => {
          holdTimer = 0;
          const finger = fingers.get(event.pointerId);
          if (!finger || fingers.size !== 1 || !editor.hold(finger.x, finger.y)) return;
          fingers.clear();
          openHeld();
        }, HOLD_DELAY);
      }
    } else {
      stopHold();
      editor.cancel();
      pinch = twoFingers();
    }
    refresh();
  }

  function pointerMove(event: PointerEvent) {
    const finger = fingers.get(event.pointerId);
    if (!finger) return;
    const at = local(event);
    finger.x = at.x;
    finger.y = at.y;
    if (Math.hypot(at.x - finger.from.x, at.y - finger.from.y) > HOLD_SLOP) stopHold();
    const now = twoFingers();
    if (now && pinch) {
      editor.pan(now.x - pinch.x, now.y - pinch.y);
      if (pinch.distance > 0) editor.zoom_at(now.distance / pinch.distance, now.x, now.y);
      pinch = now;
      showZoom();
    } else if (fingers.size === 1 && !pinch) {
      editor.drag(at.x, at.y);
    }
    refresh();
  }

  function pointerUp(event: PointerEvent) {
    const finger = fingers.get(event.pointerId);
    if (!finger) return;
    fingers.delete(event.pointerId);
    stopHold();
    if (pinch) {
      if (fingers.size === 0) pinch = null;
      return;
    }
    const lifted = editor.up(finger.x, finger.y, performance.now());
    refresh();
    if (lifted === 'write') startWriting();
  }

  function wheel(event: WheelEvent) {
    event.preventDefault();
    const at = local(event);
    if (event.ctrlKey || event.metaKey) {
      editor.zoom_at(Math.exp(-event.deltaY * 0.01), at.x, at.y);
      showZoom();
    } else {
      editor.pan(-event.deltaX, -event.deltaY);
    }
    refresh();
  }

  // Typing on the canvas.
  /** When the keyboard last opened: the browser's own double click, landing on the field just put there, does not pick a word. */
  let writingSince = 0;

  function keepCaret(event: MouseEvent) {
    if (performance.now() - writingSince < 600) event.preventDefault();
  }

  async function startWriting() {
    if (!editor.write()) return;
    writingSince = performance.now();
    field = JSON.parse(editor.field());
    typed = field?.text ?? '';
    await tick();
    place();
    textarea?.focus();
    if (field?.fresh) textarea?.select();
    else textarea?.setSelectionRange(typed.length, typed.length);
  }

  function follow() {
    editor.typed(typed);
    field = JSON.parse(editor.field());
    refresh();
  }

  async function finishWriting() {
    if (!field) return '';
    const written = editor.finish(typed);
    field = null;
    textarea?.blur();
    await tick();
    place();
    return written;
  }

  /** The text's place in the field, in the middle of its shape as the canvas draws it. */
  /** The least room a text typed in a shape is given before it wraps, and what the caret takes after it. */
  const LEAST_FIELD = 120;
  const CARET_ROOM = 20;
  let measurer: CanvasRenderingContext2D | null = null;

  function measure(text: string, size: number): number {
    measurer ??= document.createElement('canvas').getContext('2d');
    if (!measurer) return 0;
    measurer.font = `${size}px Inter, sans-serif`;
    return measurer.measureText(text).width;
  }

  const fieldStyle = $derived.by(() => {
    if (!field) return '';
    const lines = Math.max(typed.split('\n').length, 1);
    const line = field.size * 1.3;
    const height = Math.min(lines * line, Math.max(field.h, line));
    const top = field.y + (field.h - height) / 2;
    // As wide as its longest line, up to the room the shape gives it, and never narrower than a word: the text may
    // run out of its shape while it is typed, as on the canvas.
    const width = (text: string) => measure(text, field!.size);
    const longest = Math.max(0, ...typed.split('\n').map(width));
    const widest = Math.max(0, ...typed.split(/\s+/).map(width));
    const inner = Math.max(field.w, Math.min(longest, Math.max(field.w, LEAST_FIELD)), widest) + CARET_ROOM;
    const left = field.align === 'left' ? field.x : field.align === 'right' ? field.x + field.w - inner : field.x + (field.w - inner) / 2;
    return `left:${left}px;top:${top}px;width:${inner}px;height:${height}px;font-size:${field.size}px;line-height:${line}px;text-align:${field.align}`;
  });

  // The bars and the sheets.
  async function undo() {
    if ((await finishWriting()) === 'dropped') return;
    if (editor.undo()) refresh();
  }

  async function redo() {
    await finishWriting();
    if (editor.redo()) refresh();
  }

  function act(name: string) {
    editor.act(name);
    refresh();
  }

  function toggleShapes() {
    if (sheet === 'shapes') {
      sheet = null;
      return;
    }
    editor.act('select');
    offered = JSON.parse(editor.offered());
    sheet = 'shapes';
    refresh();
  }

  async function addShape(index: number) {
    await finishWriting();
    sheet = null;
    const write = editor.place(index);
    refresh();
    if (write) startWriting();
  }

  /** Where the canvas stood before it moved up for the sheet of properties, and where it moved to. */
  let liftedFor: { before: number; after: number } | null = null;

  function openProps() {
    props = JSON.parse(editor.properties(dark));
    sheet = 'props';
    // The selection stays above the sheet: the canvas moves up the least that shows it.
    const over = overlay;
    if (!over) return;
    const bottoms = [...over.rings.map((r) => r.y + r.h), ...over.lines.flatMap((points) => points.filter((_, i) => i % 2 === 1))];
    const bottom = Math.max(...bottoms);
    const room = size.h - (propsRests[0] ?? 0) - 12 - HANDLE;
    const shift = bottom - room;
    if (shift > 0) {
      const before = editor.view()[1];
      editor.pan(0, -shift);
      liftedFor = { before, after: editor.view()[1] };
      refresh();
    }
  }

  function closeProps() {
    sheet = null;
    props = null;
    if (liftedFor && Math.abs(editor.view()[1] - liftedFor.after) < 0.5) {
      editor.pan(0, liftedFor.before - liftedFor.after);
    }
    liftedFor = null;
    refresh();
  }

  function openHeld() {
    held = JSON.parse(editor.held());
    if (held) sheet = 'held';
    refresh();
  }

  function closeHeld() {
    sheet = null;
    held = null;
    editor.act('dropLocked');
    refresh();
  }

  function heldAct(name: string) {
    sheet = null;
    held = null;
    if (name === 'write') {
      refresh();
      startWriting();
      return;
    }
    act(name);
  }

  function set(name: string, value: string) {
    if (editor.set(name, value)) refresh();
  }

  async function back() {
    await finishWriting();
    onclose();
  }

  onMount(() => {
    const style = getComputedStyle(probe);
    insets = { top: parseFloat(style.paddingTop) || 0, bottom: parseFloat(style.paddingBottom) || 0 };
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      size = { w: entry.contentRect.width, h: entry.contentRect.height };
    });
    observer.observe(host);
    canvas.addEventListener('wheel', wheel, { passive: false });
    const fonts = () => redraw();
    document.fonts.addEventListener('loadingdone', fonts);
    return () => {
      observer.disconnect();
      canvas.removeEventListener('wheel', wheel);
      document.fonts.removeEventListener('loadingdone', fonts);
      cancelAnimationFrame(frame);
      clearTimeout(holdTimer);
      clearTimeout(zoomTimer);
    };
  });

  $effect(() => {
    void [size, covered.top, covered.bottom];
    if (size.w && size.h) place();
  });

  $effect(() => {
    void dark;
    redraw();
  });

  /** The page shrinks behind a sheet of shapes or actions, as Vaul's `shouldScaleBackground`. */
  const page = $derived.by(() => {
    const open = sheet === 'shapes' || sheet === 'held' ? behind : 0;
    const scale = 1 - (26 / Math.max(size.w, 1)) * open;
    return `transform: translateY(${14 * open}px) scale(${scale}); border-radius: ${8 * open}px`;
  });
</script>

<div class="board" class:dark>
  <div class="probe" bind:this={probe}></div>
  <div class="page" style={page}>
    <div class="host" bind:this={host}>
      <canvas
        bind:this={canvas}
        onpointerdown={pointerDown}
        onpointermove={pointerMove}
        onpointerup={pointerUp}
        onpointercancel={pointerUp}
      ></canvas>
    </div>

    <header style:padding-top="{insets.top}px">
      <button class="icon" aria-label={tr('phone.back')} onclick={back}><span class="back">{@html icons.back}</span></button>
      <h1>{overlay?.title ?? ''}</h1>
      <button class="icon" aria-label={tr('phone.undo')} disabled={!overlay?.canUndo} onclick={undo}>{@html icons.undo}</button>
      <button class="icon" aria-label={tr('phone.redo')} disabled={!overlay?.canRedo} onclick={redo}>{@html icons.redo}</button>
    </header>

    {#if overlay?.refused}
      <p class="refused" style:top="{covered.top}px" role="alert">{overlay.refused}</p>
    {/if}

    {#if zoomShown && overlay}
      <div class="zoom" style:top="{covered.top + 16}px"><span>{Math.round(overlay.zoom * 100)}%</span></div>
    {/if}

    {#if overlay?.row && !sheet && !writing}
      {@const row = overlay.row}
      <div class="row-place" style:top="{row.y}px">
        <div class="row" style:width="{row.w}px">
          {#if row.editText}
            <button onclick={startWriting}>{tr('phone.edit_text')}</button><i></i>
          {/if}
          {#if row.link}
            <button onclick={() => act('link')}>{tr('phone.link')}</button><i></i>
          {/if}
          {#if row.duplicate}
            <button onclick={() => act('duplicate')}>{tr('phone.duplicate')}</button><i></i>
          {/if}
          <button onclick={openProps}>{tr('side.properties')}</button><i></i>
          <button class="danger" onclick={() => act('delete')}>{tr('phone.delete')}</button>
        </div>
      </div>
    {/if}

    {#if field}
      <textarea
        class="field"
        bind:this={textarea}
        bind:value={typed}
        style={fieldStyle}
        rows="1"
        aria-label={field.kind}
        oninput={follow}
        onmousedown={keepCaret}
      ></textarea>
      <div class="typing" style:padding-bottom="{insets.bottom}px">
        <span>{field.kind}</span>
        <button onclick={finishWriting}>{tr('phone.done')}</button>
      </div>
    {:else}
      <div class="dock-place" style:bottom="{covered.bottom - DOCK}px">
        <div class="dock">
          {#each [
            { label: tr('tools.label.select'), icon: icons.select, on: !overlay?.linkTool && sheet !== 'shapes', run: () => { sheet = null; act('select'); } },
            { label: tr('phone.shape'), icon: icons.shape, on: sheet === 'shapes', run: toggleShapes },
            { label: tr('tools.label.link'), icon: icons.link, on: !!overlay?.linkTool, run: () => { sheet = null; act('link'); } },
            { label: tr('phone.text'), icon: icons.text, on: false, run: () => addShape(-1) },
          ] as tool (tool.label)}
            <button class:on={tool.on} aria-pressed={tool.on} onclick={tool.run}>
              <span class="glyph">{@html tool.icon}</span>
              <span>{tool.label}</span>
            </button>
          {/each}
        </div>
      </div>
    {/if}
  </div>

  {#if sheet === 'shapes'}
    <Sheet title={tr('phone.shape')} rests={[0]} onclose={() => (sheet = null)} onshown={(open) => (behind = open)}>
      <div class="shapes">
        {#each offered as shape (shape.index)}
          <button style:width="{100 / across}%" aria-label={shape.label} onclick={() => addShape(shape.index)}>
            <svg viewBox="0 0 18 18" aria-hidden="true">
              {#each shape.marks as mark, i (i)}
                <path d={pathOf(mark)} class:fill={mark.fill} />
              {/each}
            </svg>
            <span>{shape.label}</span>
          </button>
        {/each}
      </div>
    </Sheet>
  {/if}

  {#if sheet === 'props' && props}
    <Sheet title={tr('side.properties')} kind={props.kind} rests={propsRests} onclose={closeProps}>
      <Properties {props} onset={set} />
    </Sheet>
  {/if}

  {#if sheet === 'held' && held}
    <Sheet title={held.title} kind={held.kind} rests={[0]} onclose={closeHeld} onshown={(open) => (behind = open)}>
      <div class="held">
        {#if held.locked}
          <button onclick={() => heldAct('unlock')}>{@html icons.unlock}<span>{tr('phone.unlock')}</span></button>
        {:else}
          {#if held.editText}
            <button onclick={() => heldAct('write')}>{@html icons.pencil}<span>{tr('phone.edit_text')}</span></button>
          {/if}
          {#if held.link}
            <button onclick={() => heldAct('link')}>{@html icons.link}<span>{tr('phone.link_to')}</span></button>
          {/if}
          <button onclick={() => heldAct('gather')}>{@html icons.select}<span>{tr('phone.select_more')}</span></button>
          {#if held.duplicate}
            <button onclick={() => heldAct('duplicate')}>{@html icons.copy}<span>{tr('phone.duplicate')}</span></button>
          {/if}
          <button onclick={() => heldAct('front')}>{@html icons.toFront}<span>{tr('phone.to_front')}</span></button>
          <button onclick={() => heldAct('back')}>{@html icons.toBack}<span>{tr('phone.to_back')}</span></button>
          {#if held.lock}
            <button onclick={() => heldAct('lock')}>{@html icons.lock}<span>{tr('phone.lock')}</span></button>
          {/if}
          <hr />
          <button class="danger" onclick={() => heldAct('delete')}>{@html icons.trash}<span>{tr('phone.delete')}</span></button>
        {/if}
      </div>
    </Sheet>
  {/if}
</div>

<style>
  .board {
    --phone-font: 'Inter', 'Geist', system-ui, sans-serif;
    --floating: var(--raised);
    --floating-line: var(--hairline);
    --float-shadow: 0 8px 24px rgb(0 0 0 / 0.1), 0 1px 2px rgb(0 0 0 / 0.06);
    --sheet-shadow: 0 -1px 0 var(--hairline), 0 -8px 32px rgb(0 0 0 / 0.12);
    --chosen: var(--raised);
    --chosen-shadow: 0 1px 2px rgb(0 0 0 / 0.05), 0 2px 6px rgb(0 0 0 / 0.05);
    --grab: var(--hairline-strong);
    --swatch-edge: rgb(0 0 0 / 0.1);
    --scrim: 0.32;
    position: fixed;
    inset: 0;
    z-index: 10;
    overflow: hidden;
    background: #000;
    font-family: var(--phone-font);
    color: var(--text);
  }
  .board.dark {
    --floating: var(--recessed);
    --floating-line: var(--hairline-strong);
    --float-shadow: 0 8px 24px rgb(0 0 0 / 0.6), 0 0 0 1px rgb(255 255 255 / 0.04);
    --sheet-shadow: 0 0 0 1px var(--hairline-strong);
    --chosen: #262626;
    --chosen-shadow: none;
    --grab: #3a3a3a;
    --swatch-edge: rgb(255 255 255 / 0.12);
    --scrim: 0.6;
  }
  .probe {
    position: absolute;
    visibility: hidden;
    padding-top: env(safe-area-inset-top);
    padding-bottom: env(safe-area-inset-bottom);
  }
  .page {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: var(--chrome);
    transform-origin: 50% 0;
  }
  .host {
    position: absolute;
    inset: 0;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    touch-action: none;
  }
  button {
    font-family: var(--phone-font);
    -webkit-tap-highlight-color: transparent;
    cursor: pointer;
  }
  header {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    display: flex;
    align-items: center;
    height: calc(52px + env(safe-area-inset-top));
    padding: 0 4px;
    border-bottom: 1px solid var(--hairline);
    background: var(--chrome);
    box-sizing: border-box;
  }
  h1 {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 0 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 600 16px/22px var(--phone-font);
  }
  .icon {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
  }
  .icon :global(svg) {
    width: 22px;
    height: 22px;
  }
  .icon .back :global(svg) {
    width: 24px;
    height: 24px;
  }
  .icon .back {
    display: grid;
  }
  .icon:disabled {
    color: var(--text-faint);
    opacity: 0.55;
    cursor: default;
  }
  .refused {
    position: absolute;
    left: 0;
    right: 0;
    margin: 0;
    padding: 8px 12px;
    background: var(--danger-wash, var(--accent-wash));
    color: var(--danger);
    font: 400 14px/20px var(--phone-font);
  }
  .zoom {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }
  .zoom span {
    display: flex;
    align-items: center;
    height: 36px;
    padding: 0 14px;
    border-radius: 18px;
    background: var(--floating);
    box-shadow: var(--float-shadow);
    font: 400 15px/20px 'Ancolia Mono', monospace;
  }
  .row-place {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    justify-content: center;
    pointer-events: none;
  }
  .row {
    display: flex;
    align-items: center;
    height: 44px;
    padding: 0 4px;
    border-radius: 12px;
    background: var(--floating);
    box-shadow: var(--float-shadow);
    pointer-events: auto;
  }
  .row button {
    flex: 1 1 auto;
    height: 44px;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    font-size: 14px;
    white-space: nowrap;
    transition: background-color 120ms ease;
  }
  .row i {
    flex: none;
    width: 1px;
    height: 100%;
    background: var(--floating-line);
  }
  .danger {
    color: var(--danger) !important;
  }
  .dock-place {
    position: absolute;
    left: 16px;
    right: 16px;
    height: 60px;
    display: flex;
    justify-content: center;
  }
  .dock {
    display: flex;
    gap: 2px;
    width: 100%;
    max-width: 412px;
    height: 100%;
    padding: 4px;
    border-radius: 14px;
    background: var(--raised);
    box-shadow: var(--float-shadow);
  }
  .dock button {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 0;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: var(--text-muted);
    font: 400 11.5px/14px var(--phone-font);
    white-space: nowrap;
    transition: background-color 120ms ease, color 120ms ease;
  }
  .dock button.on {
    background: var(--accent-wash);
    color: var(--accent-text);
  }
  .glyph {
    display: grid;
    width: 22px;
    height: 22px;
  }
  .glyph :global(svg) {
    width: 100%;
    height: 100%;
  }
  .field {
    position: absolute;
    margin: 0;
    padding: 0 4px;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font-family: 'Inter', sans-serif;
    resize: none;
    overflow: hidden;
    touch-action: manipulation;
  }
  .typing {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    border-top: 1px solid var(--hairline);
    background: var(--chrome);
  }
  .typing {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: calc(52px + env(safe-area-inset-bottom));
    padding-left: 16px;
    padding-right: 8px;
    box-sizing: border-box;
  }
  .typing span {
    font-size: 14px;
    color: var(--text-muted);
  }
  .typing button {
    height: 36px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: var(--text);
    color: var(--chrome);
    font: 600 14px/18px var(--phone-font);
  }
  .shapes {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    row-gap: 4px;
    padding: 0 16px 8px;
  }
  .shapes button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    min-height: 56px;
    padding: 4px 0;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: var(--text);
    font: 400 13px/18px var(--phone-font);
    text-align: center;
  }
  .shapes svg {
    width: 22px;
    height: 22px;
    fill: none;
    stroke: var(--text-muted);
    stroke-width: 1.2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .shapes path.fill {
    fill: var(--text-muted);
  }
  .held {
    display: flex;
    flex-direction: column;
    padding-bottom: 8px;
  }
  .held button {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 52px;
    padding: 0 14px;
    border: 0;
    background: transparent;
    color: var(--text);
    font: 400 16px/22px var(--phone-font);
    text-align: left;
  }
  .held button :global(svg) {
    flex: none;
    width: 22px;
    height: 22px;
    color: var(--text-muted);
  }
  .held button.danger :global(svg) {
    color: var(--danger);
  }
  hr {
    width: calc(100% - 32px);
    margin: 4px 16px;
    border: 0;
    border-top: 1px solid var(--hairline);
  }
</style>
