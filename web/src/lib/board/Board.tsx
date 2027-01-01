import { useEffect, useLayoutEffect, useReducer, useRef, type CSSProperties, type PointerEvent as ReactPointerEvent } from 'react';
import { Icon } from '@/components/icon';
import { Sheet, useSheet } from '@/components/sheet';
import { Button } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import { cn } from '@/lib/utils';
import { themeOf, type Shape } from '../core';
import { tr } from '../i18n';
import { Images, paint, type View } from '../painter';
import type { Editor, Field, Held, Offered, Overlay, Properties as Props } from './editor';
import styles from './Board.module.css';
import { icons } from './icons';
import { Properties } from './Properties';

// The phone canvas (crates/cardinal/src/phone/board.rs and toolbar.rs) over the Rust core: the core decides what a
// touch does, this paints the diagram and the controls over it.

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
/** The least room a text typed in a shape is given before it wraps, and what the caret takes after it. */
const LEAST_FIELD = 120;
const CARET_ROOM = 20;

type SheetKind = 'shapes' | 'props' | 'held';

/** The board's sheets are drawn outside it, over the whole page, in its type. */
const BOARD_SHEET = "font-['Inter','Geist',system-ui,sans-serif]";

interface State {
  size: { w: number; h: number };
  insets: { top: number; bottom: number };
  overlay: Overlay | null;
  /** The sheet the board is in, and the one drawn, which stays while it goes down. */
  sheet: SheetKind | null;
  drawn: SheetKind | null;
  props: Props | null;
  held: Held | null;
  /** Set when an action of the long-press sheet ran, so closing it keeps what the action chose. */
  heldActed: boolean;
  offered: Offered[];
  field: Field | null;
  typed: string;
  zoomShown: boolean;
  /** Where the canvas stood before it moved up for the sheet of properties, and where it moved to. */
  liftedFor: { before: number; after: number } | null;
}

let measurer: CanvasRenderingContext2D | null = null;

function measure(text: string, size: number, font = 'Inter, sans-serif'): number {
  measurer ??= document.createElement('canvas').getContext('2d');
  if (!measurer) return 0;
  measurer.font = `${size}px ${font}`;
  return measurer.measureText(text).width;
}

/** An icon's mark as SVG path data. */
function pathOf(mark: Offered['marks'][number]): string {
  const points: string[] = [];
  for (let i = 0; i + 1 < mark.points.length; i += 2) points.push(`${mark.points[i]} ${mark.points[i + 1]}`);
  return `M${points.join('L')}${mark.closed ? 'Z' : ''}`;
}

export function Board({ editor, dark, onClose }: { editor: Editor; dark: boolean; onClose: () => void }) {
  const [, render] = useReducer((count: number) => count + 1, 0);
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const probe = useRef<HTMLDivElement>(null);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const state = useRef<State>({
    size: { w: 0, h: 0 },
    insets: { top: 0, bottom: 0 },
    overlay: null,
    sheet: null,
    drawn: null,
    props: null,
    held: null,
    heldActed: false,
    offered: [],
    field: null,
    typed: '',
    zoomShown: false,
    liftedFor: null,
  });
  const st = state.current;
  const darkNow = useRef(dark);
  darkNow.current = dark;
  /** Promises resolved once React has committed the next render. */
  const ticks = useRef<(() => void)[]>([]);
  const frame = useRef(0);
  const holdTimer = useRef(0);
  const zoomTimer = useRef(0);
  const fingers = useRef(new Map<number, { x: number; y: number; from: { x: number; y: number } }>());
  const pinch = useRef<{ distance: number; x: number; y: number } | null>(null);
  /** When the keyboard last opened: the browser's own double click, landing on the field just put there, does not pick a word. */
  const writingSince = useRef(0);
  const images = useRef<Images | null>(null);
  images.current ??= new Images(
    (key) => editor.image(key) ?? undefined,
    () => redraw(),
  );

  const writing = st.field !== null;
  const covered = {
    top: st.insets.top + BAR,
    bottom: st.insets.bottom + (writing ? ROW : DOCK + Math.max(DOCK_LIFT, LEAST_LIFT - st.insets.bottom)),
  };
  const coveredNow = useRef(covered);
  coveredNow.current = covered;
  const full = st.size.h - st.insets.top - 8;
  const half = Math.min(HALF, (st.size.h - st.insets.bottom) * 0.5) + st.insets.bottom;
  const propsRests = [Math.min(half, full), full];

  function tick(): Promise<void> {
    return new Promise((resolve) => {
      ticks.current.push(resolve);
      render();
    });
  }

  useLayoutEffect(() => {
    const waiting = ticks.current;
    ticks.current = [];
    for (const resolve of waiting) resolve();
  });

  function refresh() {
    st.overlay = JSON.parse(editor.overlay());
    if (st.sheet === 'props') st.props = JSON.parse(editor.properties(darkNow.current));
    redraw();
    render();
  }

  function redraw() {
    if (!frame.current) frame.current = requestAnimationFrame(draw);
  }

  function draw() {
    frame.current = 0;
    const target = canvas.current;
    const { w, h } = st.size;
    if (!target || !w || !h) return;
    const ratio = window.devicePixelRatio || 1;
    const width = Math.round(w * ratio);
    const height = Math.round(h * ratio);
    if (target.width !== width || target.height !== height) {
      target.width = width;
      target.height = height;
    }
    const ctx = target.getContext('2d');
    if (!ctx) return;
    const isDark = darkNow.current;
    const theme = themeOf(isDark);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.fillStyle = theme.sheet;
    ctx.fillRect(0, 0, w, h);
    const [ox = 0, oy = 0, zoom = 1] = editor.view();
    const view: View = { ox, oy, zoom };
    dots(ctx, view, isDark);
    const shapes: Shape[] = JSON.parse(editor.scene(isDark));
    if (images.current) paint(ctx, shapes, view, images.current);
    if (st.overlay) marks(ctx, st.overlay, theme.accent, theme.sheet, isDark);
  }

  /** The dot grid of the canvas: every 20 units, doubled while the dots would be under 12 pixels apart. */
  function dots(ctx: CanvasRenderingContext2D, view: View, isDark: boolean) {
    let step = 20;
    while (step * view.zoom < 12) step *= 2;
    const gap = step * view.zoom;
    const x0 = ((view.ox % gap) + gap) % gap;
    const y0 = ((view.oy % gap) + gap) % gap;
    ctx.fillStyle = isDark ? '#2a2a2a' : '#d4d4d4';
    ctx.beginPath();
    for (let x = x0; x < st.size.w; x += gap) {
      for (let y = y0; y < st.size.h; y += gap) {
        ctx.moveTo(x + 0.75, y);
        ctx.arc(x, y, 0.75, 0, Math.PI * 2);
      }
    }
    ctx.fill();
  }

  /** The rings, handles and the line being drawn over the diagram. */
  function marks(ctx: CanvasRenderingContext2D, over: Overlay, accent: string, sheet: string, isDark: boolean) {
    ctx.setLineDash([]);
    if (over.field) {
      const [x, y, w, h] = over.field;
      ctx.fillStyle = isDark ? 'rgba(255, 92, 114, 0.14)' : 'rgba(196, 30, 58, 0.10)';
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
    const trace = (points: number[]) => {
      ctx.beginPath();
      ctx.moveTo(points[0] ?? 0, points[1] ?? 0);
      for (let i = 2; i + 1 < points.length; i += 2) ctx.lineTo(points[i] ?? 0, points[i + 1] ?? 0);
    };
    for (const points of over.lines) {
      if (points.length < 4) continue;
      trace(points);
      ctx.strokeStyle = accent;
      ctx.lineWidth = RING_LINE * 2.4;
      ctx.stroke();
    }
    for (const head of over.heads) {
      if (head.points.length < 4) continue;
      trace(head.points);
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
      ctx.fillStyle = sheet;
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

  function place() {
    const room = coveredNow.current;
    editor.set_room(st.size.w, st.size.h, room.top, room.bottom);
    refresh();
  }

  // Touch: one finger goes to the core, two pinch the view. A finger resting on a shape opens its actions.
  function local(event: { clientX: number; clientY: number }) {
    const box = canvas.current?.getBoundingClientRect();
    return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) };
  }

  function twoFingers() {
    const [a, b] = [...fingers.current.values()];
    if (!a || !b) return null;
    return { distance: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  }

  function stopHold() {
    clearTimeout(holdTimer.current);
    holdTimer.current = 0;
  }

  function showZoom() {
    st.zoomShown = true;
    clearTimeout(zoomTimer.current);
    zoomTimer.current = window.setTimeout(() => {
      st.zoomShown = false;
      render();
    }, ZOOM_SHOWN);
  }

  function pointerDown(event: ReactPointerEvent<HTMLCanvasElement>) {
    if (event.pointerType === 'mouse' && event.button !== 0) return;
    const at = local(event);
    event.currentTarget.setPointerCapture(event.pointerId);
    fingers.current.set(event.pointerId, { ...at, from: at });
    if (st.field) {
      void finishWriting();
      return;
    }
    if (fingers.current.size === 1) {
      editor.down(at.x, at.y);
      if (editor.holds(at.x, at.y)) {
        const id = event.pointerId;
        holdTimer.current = window.setTimeout(() => {
          holdTimer.current = 0;
          const finger = fingers.current.get(id);
          if (!finger || fingers.current.size !== 1 || !editor.hold(finger.x, finger.y)) return;
          fingers.current.clear();
          openHeld();
        }, HOLD_DELAY);
      }
    } else {
      stopHold();
      editor.cancel();
      pinch.current = twoFingers();
    }
    refresh();
  }

  function pointerMove(event: ReactPointerEvent) {
    const finger = fingers.current.get(event.pointerId);
    if (!finger) return;
    const at = local(event);
    finger.x = at.x;
    finger.y = at.y;
    if (Math.hypot(at.x - finger.from.x, at.y - finger.from.y) > HOLD_SLOP) stopHold();
    const now = twoFingers();
    const before = pinch.current;
    if (now && before) {
      editor.pan(now.x - before.x, now.y - before.y);
      if (before.distance > 0) editor.zoom_at(now.distance / before.distance, now.x, now.y);
      pinch.current = now;
      showZoom();
    } else if (fingers.current.size === 1 && !before) {
      editor.drag(at.x, at.y);
    }
    refresh();
  }

  function pointerUp(event: ReactPointerEvent) {
    const finger = fingers.current.get(event.pointerId);
    if (!finger) return;
    fingers.current.delete(event.pointerId);
    stopHold();
    if (pinch.current) {
      if (fingers.current.size === 0) pinch.current = null;
      return;
    }
    const lifted = editor.up(finger.x, finger.y, performance.now());
    refresh();
    if (lifted === 'write') void startWriting();
  }

  // Typing on the canvas.
  async function startWriting() {
    if (!editor.write()) return;
    writingSince.current = performance.now();
    st.field = JSON.parse(editor.field());
    st.typed = st.field?.text ?? '';
    await tick();
    place();
    const field = textarea.current;
    field?.focus();
    if (st.field?.fresh) field?.select();
    else field?.setSelectionRange(st.typed.length, st.typed.length);
  }

  function follow(text: string) {
    st.typed = text;
    editor.typed(text);
    st.field = JSON.parse(editor.field());
    refresh();
  }

  async function finishWriting() {
    if (!st.field) return '';
    const written = editor.finish(st.typed);
    st.field = null;
    textarea.current?.blur();
    await tick();
    place();
    return written;
  }

  /** The text's place in the field, in the middle of its shape as the canvas draws it. */
  function fieldStyle(field: Field): CSSProperties {
    const lines = Math.max(st.typed.split('\n').length, 1);
    const line = field.size * 1.3;
    const height = Math.min(lines * line, Math.max(field.h, line));
    const top = field.y + (field.h - height) / 2;
    // As wide as its longest line, up to the room the shape gives it, and never narrower than a word: the text may
    // run out of its shape while it is typed, as on the canvas.
    const width = (text: string) => measure(text, field.size);
    const longest = Math.max(0, ...st.typed.split('\n').map(width));
    const widest = Math.max(0, ...st.typed.split(/\s+/).map(width));
    const inner = Math.max(field.w, Math.min(longest, Math.max(field.w, LEAST_FIELD)), widest) + CARET_ROOM;
    const left = field.align === 'left' ? field.x : field.align === 'right' ? field.x + field.w - inner : field.x + (field.w - inner) / 2;
    return { left, top, width: inner, height, fontSize: field.size, lineHeight: `${line}px`, textAlign: field.align };
  }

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

  function openSheet(kind: SheetKind) {
    st.sheet = kind;
    st.drawn = kind;
  }

  function toggleShapes() {
    if (st.sheet === 'shapes') {
      st.sheet = null;
      render();
      return;
    }
    editor.act('select');
    st.offered = JSON.parse(editor.offered());
    openSheet('shapes');
    refresh();
  }

  async function addShape(index: number) {
    await finishWriting();
    st.sheet = null;
    const write = editor.place(index);
    refresh();
    if (write) void startWriting();
  }

  function openProps() {
    st.props = JSON.parse(editor.properties(darkNow.current));
    openSheet('props');
    render();
    // The selection stays above the sheet: the canvas moves up the least that shows it.
    const over = st.overlay;
    if (!over) return;
    const bottoms = [...over.rings.map((r) => r.y + r.h), ...over.lines.flatMap((points) => points.filter((_, i) => i % 2 === 1))];
    const bottom = Math.max(...bottoms);
    const room = st.size.h - (propsRests[0] ?? 0) - 12 - HANDLE;
    const shift = bottom - room;
    if (shift > 0) {
      const before = editor.view()[1] ?? 0;
      editor.pan(0, -shift);
      st.liftedFor = { before, after: editor.view()[1] ?? 0 };
      refresh();
    }
  }

  /** The sheet drawn is down: what closing it leaves behind. */
  function sheetGone() {
    const kind = st.drawn;
    st.drawn = null;
    st.sheet = null;
    if (kind === 'props') {
      st.props = null;
      const lifted = st.liftedFor;
      if (lifted && Math.abs((editor.view()[1] ?? 0) - lifted.after) < 0.5) editor.pan(0, lifted.before - lifted.after);
      st.liftedFor = null;
    } else if (kind === 'held') {
      st.held = null;
      if (!st.heldActed) editor.act('dropLocked');
    }
    refresh();
  }

  function openHeld() {
    st.held = JSON.parse(editor.held());
    st.heldActed = false;
    if (st.held) openSheet('held');
    refresh();
  }

  function heldAct(name: string) {
    st.sheet = null;
    st.heldActed = true;
    if (name === 'write') {
      refresh();
      void startWriting();
      return;
    }
    act(name);
  }

  function set(name: string, value: string) {
    if (editor.set(name, value)) refresh();
  }

  async function back() {
    await finishWriting();
    onClose();
  }

  useEffect(() => {
    const target = host.current;
    const paper = canvas.current;
    if (probe.current) {
      const style = getComputedStyle(probe.current);
      st.insets = { top: parseFloat(style.paddingTop) || 0, bottom: parseFloat(style.paddingBottom) || 0 };
    }
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      st.size = { w: entry.contentRect.width, h: entry.contentRect.height };
      render();
    });
    if (target) observer.observe(target);
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const at = local(event);
      if (event.ctrlKey || event.metaKey) {
        editor.zoom_at(Math.exp(-event.deltaY * 0.01), at.x, at.y);
        showZoom();
      } else {
        editor.pan(-event.deltaX, -event.deltaY);
      }
      refresh();
    };
    paper?.addEventListener('wheel', wheel, { passive: false });
    const fonts = () => redraw();
    document.fonts.addEventListener('loadingdone', fonts);
    return () => {
      observer.disconnect();
      paper?.removeEventListener('wheel', wheel);
      document.fonts.removeEventListener('loadingdone', fonts);
      cancelAnimationFrame(frame.current);
      clearTimeout(holdTimer.current);
      clearTimeout(zoomTimer.current);
    };
    // The owner keys the board by the file it edits, so one board only ever has one editor.
  }, []);

  useEffect(() => {
    if (st.size.w && st.size.h) place();
  }, [st.size.w, st.size.h, covered.top, covered.bottom]);

  useEffect(() => {
    if (st.sheet === 'props') st.props = JSON.parse(editor.properties(dark));
    redraw();
    render();
  }, [dark]);

  const across = (() => {
    const longest = st.offered
      .flatMap((shape) => shape.label.split(/\s+/))
      .reduce((most, word) => Math.max(most, measure(word, 13, 'Inter') + 4), CELL);
    return Math.max(Math.floor((st.size.w - 32) / longest), 1);
  })();

  const overlay = st.overlay;
  const row = overlay?.row;
  const tools = [
    {
      label: tr('tools.label.select'),
      icon: icons.select,
      on: !overlay?.linkTool && st.sheet !== 'shapes',
      run: () => {
        st.sheet = null;
        act('select');
      },
    },
    { label: tr('phone.shape'), icon: icons.shape, on: st.sheet === 'shapes', run: toggleShapes },
    {
      label: tr('tools.label.link'),
      icon: icons.link,
      on: !!overlay?.linkTool,
      run: () => {
        st.sheet = null;
        act('link');
      },
    },
    { label: tr('phone.text'), icon: icons.text, on: false, run: () => void addShape(-1) },
  ];

  return (
    <div className={styles.board}>
      <div className={styles.probe} ref={probe} />
      <div className={styles.page} data-vaul-drawer-wrapper="">
        <div className={styles.host} ref={host}>
          <canvas ref={canvas} className={styles.canvas} onPointerDown={pointerDown} onPointerMove={pointerMove} onPointerUp={pointerUp} onPointerCancel={pointerUp} />
        </div>

        <header className={styles.header} style={{ paddingTop: st.insets.top }}>
          <Button variant="ghost" size="icon" aria-label={tr('phone.back')} onClick={() => void back()}>
            <Icon svg={icons.back} size={24} />
          </Button>
          <h1>{overlay?.title ?? ''}</h1>
          <Button variant="ghost" size="icon" aria-label={tr('phone.undo')} disabled={!overlay?.canUndo} onClick={() => void undo()}>
            <Icon svg={icons.undo} size={22} />
          </Button>
          <Button variant="ghost" size="icon" aria-label={tr('phone.redo')} disabled={!overlay?.canRedo} onClick={() => void redo()}>
            <Icon svg={icons.redo} size={22} />
          </Button>
        </header>

        {overlay?.refused && (
          <p className={styles.refused} style={{ top: covered.top }} role="alert">
            {overlay.refused}
          </p>
        )}

        {st.zoomShown && overlay && (
          <div className={styles.zoom} style={{ top: covered.top + 16 }}>
            <span>{Math.round(overlay.zoom * 100)}%</span>
          </div>
        )}

        {row && !st.sheet && !writing && (
          <div className={styles.rowPlace} style={{ top: row.y }}>
            <div className={styles.row} style={{ width: row.w }}>
              {row.editText && (
                <>
                  <Button variant="ghost" onClick={() => void startWriting()}>
                    {tr('phone.edit_text')}
                  </Button>
                  <i />
                </>
              )}
              {row.link && (
                <>
                  <Button variant="ghost" onClick={() => act('link')}>
                    {tr('phone.link')}
                  </Button>
                  <i />
                </>
              )}
              {row.duplicate && (
                <>
                  <Button variant="ghost" onClick={() => act('duplicate')}>
                    {tr('phone.duplicate')}
                  </Button>
                  <i />
                </>
              )}
              <Button variant="ghost" onClick={openProps}>
                {tr('side.properties')}
              </Button>
              <i />
              <Button variant="ghost" className={styles.danger} onClick={() => act('delete')}>
                {tr('phone.delete')}
              </Button>
            </div>
          </div>
        )}

        {st.field ? (
          <>
            <textarea
              className={styles.field}
              ref={textarea}
              value={st.typed}
              style={fieldStyle(st.field)}
              rows={1}
              aria-label={st.field.kind}
              onChange={(event) => follow(event.currentTarget.value)}
              onMouseDown={(event) => {
                if (performance.now() - writingSince.current < 600) event.preventDefault();
              }}
            />
            <div className={styles.typing} style={{ paddingBottom: st.insets.bottom }}>
              <span>{st.field.kind}</span>
              <Button onClick={() => void finishWriting()}>{tr('phone.done')}</Button>
            </div>
          </>
        ) : (
          <div className={styles.dockPlace} style={{ bottom: covered.bottom - DOCK }}>
            <div className={styles.dock}>
              {tools.map((tool) => (
                <Button key={tool.label} variant="ghost" aria-pressed={tool.on} onClick={tool.run}>
                  <Icon svg={tool.icon} size={22} />
                  <span>{tool.label}</span>
                </Button>
              ))}
            </div>
          </div>
        )}
      </div>

      {st.drawn === 'shapes' && (
        <Sheet title={tr('phone.shape')} open={st.sheet === 'shapes'} scaleBackground onClose={sheetGone} className={BOARD_SHEET}>
          <ShapeList offered={st.offered} across={across} onPick={(index) => void addShape(index)} />
        </Sheet>
      )}

      {st.drawn === 'props' && st.props && (
        <Sheet title={tr('side.properties')} kind={st.props.kind} rests={propsRests} open={st.sheet === 'props'} onClose={sheetGone} className={BOARD_SHEET}>
          <Properties props={st.props} onSet={set} />
        </Sheet>
      )}

      {st.drawn === 'held' && st.held && (
        <Sheet title={st.held.title} kind={st.held.kind} open={st.sheet === 'held'} scaleBackground onClose={sheetGone} className={BOARD_SHEET}>
          <HeldActions held={st.held} onAct={heldAct} />
        </Sheet>
      )}
    </div>
  );
}

function ShapeList({ offered, across, onPick }: { offered: Offered[]; across: number; onPick: (index: number) => void }) {
  const { close } = useSheet();
  return (
    <div className={styles.shapes}>
      {offered.map((shape) => (
        <button
          key={shape.index}
          style={{ width: `${100 / across}%` }}
          aria-label={shape.label}
          onClick={() => {
            close();
            onPick(shape.index);
          }}
        >
          <svg viewBox="0 0 18 18" aria-hidden="true">
            {shape.marks.map((mark, i) => (
              <path key={i} d={pathOf(mark)} className={cn(mark.fill && styles.fill)} />
            ))}
          </svg>
          <span>{shape.label}</span>
        </button>
      ))}
    </div>
  );
}

function HeldActions({ held, onAct }: { held: Held; onAct: (name: string) => void }) {
  const { close } = useSheet();
  const action = (name: string, icon: string, label: string, danger = false) => (
    <button
      key={name}
      className={cn(danger && styles.danger)}
      onClick={() => {
        close();
        onAct(name);
      }}
    >
      <Icon svg={icon} size={22} />
      <span>{label}</span>
    </button>
  );
  if (held.locked) return <div className={styles.held}>{action('unlock', icons.unlock, tr('phone.unlock'))}</div>;
  return (
    <div className={styles.held}>
      {held.editText && action('write', icons.pencil, tr('phone.edit_text'))}
      {held.link && action('link', icons.link, tr('phone.link_to'))}
      {action('gather', icons.select, tr('phone.select_more'))}
      {held.duplicate && action('duplicate', icons.copy, tr('phone.duplicate'))}
      {action('front', icons.toFront, tr('phone.to_front'))}
      {action('back', icons.toBack, tr('phone.to_back'))}
      {held.lock && action('lock', icons.lock, tr('phone.lock'))}
      <Separator className="mx-4 my-1 w-auto" />
      {action('delete', icons.trash, tr('phone.delete'), true)}
    </div>
  );
}
