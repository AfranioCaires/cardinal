import { useEffect, useLayoutEffect, useReducer, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent } from 'react';
import { Icon } from '@/components/icon';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { themeOf, type Shape } from '../core';
import { tr } from '../i18n';
import { Images, paint, type View } from '../painter';
import { Editor as Core } from '../../core/cardinal_web.js';
import type { DeskOverlay, Editor, Field, Palettes, Properties as Props, RailTool, Sections } from '../board/editor';
import { Inspector } from './Inspector';
import { deskIcons } from './icons';

// The desktop canvas (crates/cardinal/src/shell and canvas) over the Rust core: the core decides what the mouse and
// the keys do, this paints the diagram, the bars around it and the controls over it.

/** How close in time and place two presses are to count as one double click. */
const DOUBLE_MS = 500;
const DOUBLE_SLOP = 4;
/** The least room a text typed in a shape is given before it wraps, and what the caret takes after it. */
const LEAST_FIELD = 120;
const CARET_ROOM = 20;
/** Pixels a wheel line and page scroll, for the browsers that count in those. */
const LINE = 16;

let measurer: CanvasRenderingContext2D | null = null;

function measure(text: string, size: number): number {
  measurer ??= document.createElement('canvas').getContext('2d');
  if (!measurer) return 0;
  measurer.font = `${size}px Inter, sans-serif`;
  return measurer.measureText(text).width;
}

function pathOf(mark: RailTool['marks'][number]): string {
  const points: string[] = [];
  for (let i = 0; i + 1 < mark.points.length; i += 2) points.push(`${mark.points[i]} ${mark.points[i + 1]}`);
  return `M${points.join('L')}${mark.closed ? 'Z' : ''}`;
}

/** A field the keys type into, where the canvas's shortcuts must stay out. */
function typingIn(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
}

interface State {
  size: { w: number; h: number };
  overlay: DeskOverlay | null;
  props: Props | null;
  sections: Sections | null;
  field: Field | null;
  typed: string;
  inspector: boolean;
  /** The last press of the mouse, to count double clicks. */
  last: { x: number; y: number; at: number; button: number; clicks: number } | null;
}

function PanelButton({ label, icon, pressed = false, onClick }: { label: string; icon: string; pressed?: boolean; onClick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          aria-label={label}
          aria-pressed={pressed}
          className="grid size-7 place-items-center rounded-md text-muted-foreground transition-colors duration-[120ms] hover:bg-accent hover:text-foreground aria-pressed:bg-recessed aria-pressed:text-foreground"
          onClick={onClick}
        >
          <Icon svg={icon} size={16} />
        </button>
      </TooltipTrigger>
      <TooltipContent side="left">{label}</TooltipContent>
    </Tooltip>
  );
}

export function Desk({ editor, dark, onClose }: { editor: Editor; dark: boolean; onClose: () => void }) {
  const [, render] = useReducer((count: number) => count + 1, 0);
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const state = useRef<State>({ size: { w: 0, h: 0 }, overlay: null, props: null, sections: null, field: null, typed: '', inspector: false, last: null });
  const st = state.current;
  const darkNow = useRef(dark);
  darkNow.current = dark;
  const rail = useRef<RailTool[]>([]);
  if (rail.current.length === 0) rail.current = JSON.parse(editor.rail());
  const [palettes] = useState<Palettes>(() => JSON.parse(Core.palettes()));
  /** What the canvas last copied, for the menu's paste when the browser keeps the clipboard from the page. */
  const copied = useRef('');
  const ticks = useRef<(() => void)[]>([]);
  const frame = useRef(0);
  /** Touch pointers go to the phone's gestures; the first finger's id, and the two-finger pinch. */
  const fingers = useRef(new Map<number, { x: number; y: number }>());
  const pinch = useRef<{ distance: number; x: number; y: number } | null>(null);
  const images = useRef<Images | null>(null);
  images.current ??= new Images(
    (key) => editor.image(key) ?? undefined,
    () => redraw(),
  );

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
    st.overlay = JSON.parse(editor.desk_overlay(darkNow.current));
    st.props = JSON.parse(editor.properties(darkNow.current));
    st.sections = st.props && st.props.count > 0 ? JSON.parse(editor.sections(darkNow.current)) : null;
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
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.fillStyle = themeOf(isDark).sheet;
    ctx.fillRect(0, 0, w, h);
    const [ox = 0, oy = 0, zoom = 1] = editor.view();
    const view: View = { ox, oy, zoom };
    dots(ctx, view, isDark);
    if (!images.current) return;
    const shapes: Shape[] = JSON.parse(editor.scene(isDark));
    paint(ctx, shapes, view, images.current);
    if (st.overlay) paint(ctx, st.overlay.shapes, view, images.current);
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

  function local(event: { clientX: number; clientY: number }) {
    const box = canvas.current?.getBoundingClientRect();
    return { x: event.clientX - (box?.left ?? 0), y: event.clientY - (box?.top ?? 0) };
  }

  function clicksAt(x: number, y: number, button: number): number {
    const now = performance.now();
    const last = st.last;
    const again = last && last.button === button && now - last.at < DOUBLE_MS && Math.hypot(x - last.x, y - last.y) < DOUBLE_SLOP;
    const clicks = again ? last.clicks + 1 : 1;
    st.last = { x, y, at: now, button, clicks };
    return clicks;
  }

  // The mouse and the pen go to the desktop's gestures; a finger to the phone's.
  function pointerDown(event: ReactPointerEvent<HTMLCanvasElement>) {
    const at = local(event);
    if (st.field) {
      void finishWriting();
      if (event.button === 0) return;
    }
    if (event.pointerType === 'touch') {
      event.currentTarget.setPointerCapture(event.pointerId);
      fingers.current.set(event.pointerId, at);
      if (fingers.current.size === 1) editor.down(at.x, at.y);
      else {
        editor.cancel();
        pinch.current = twoFingers();
      }
      refresh();
      return;
    }
    // The canvas keeps the focus where the page puts it: a field it opens, or nothing, so the keys reach the canvas.
    event.preventDefault();
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    if (event.button === 0 || event.button === 1) event.currentTarget.setPointerCapture(event.pointerId);
    const pressed = editor.press(at.x, at.y, event.button, event.shiftKey, event.ctrlKey || event.metaKey, event.altKey, clicksAt(at.x, at.y, event.button));
    refresh();
    if (pressed === 'write') void startWriting(true);
  }

  function twoFingers() {
    const [a, b] = [...fingers.current.values()];
    if (!a || !b) return null;
    return { distance: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  }

  function pointerMove(event: ReactPointerEvent) {
    const at = local(event);
    if (event.pointerType === 'touch') {
      const finger = fingers.current.get(event.pointerId);
      if (!finger) return;
      finger.x = at.x;
      finger.y = at.y;
      const now = twoFingers();
      const before = pinch.current;
      if (now && before) {
        editor.pan(now.x - before.x, now.y - before.y);
        if (before.distance > 0) editor.zoom_at(now.distance / before.distance, now.x, now.y);
        pinch.current = now;
      } else if (fingers.current.size === 1 && !before) {
        editor.drag(at.x, at.y);
      }
      refresh();
      return;
    }
    editor.pointer(at.x, at.y, event.shiftKey, event.ctrlKey || event.metaKey, event.altKey);
    refresh();
  }

  function pointerUp(event: ReactPointerEvent) {
    const at = local(event);
    if (event.pointerType === 'touch') {
      const finger = fingers.current.get(event.pointerId);
      if (!finger) return;
      fingers.current.delete(event.pointerId);
      if (pinch.current) {
        if (fingers.current.size === 0) pinch.current = null;
        return;
      }
      const lifted = editor.up(finger.x, finger.y, performance.now());
      refresh();
      if (lifted === 'write') void startWriting();
      return;
    }
    if (event.button === 2) return;
    editor.release(at.x, at.y, event.shiftKey, event.ctrlKey || event.metaKey, event.altKey);
    refresh();
  }

  function pointerLeave(event: ReactPointerEvent) {
    if (event.pointerType === 'touch' || event.buttons !== 0) return;
    editor.pointer_left();
    refresh();
  }

  // Typing on the canvas. `begun` when the core already started typing, as a double click or F2 does.
  async function startWriting(begun = false) {
    if (!begun && !editor.write()) return;
    st.field = JSON.parse(editor.field());
    st.typed = st.field?.text ?? '';
    await tick();
    const field = textarea.current;
    field?.focus();
    if (st.field?.fresh) field?.select();
    else field?.setSelectionRange(st.typed.length, st.typed.length);
    refresh();
  }

  function follow(text: string) {
    st.typed = text;
    editor.typed(text);
    st.field = JSON.parse(editor.field());
    refresh();
  }

  async function finishWriting() {
    if (!st.field) return;
    editor.finish(st.typed);
    st.field = null;
    textarea.current?.blur();
    await tick();
    refresh();
  }

  /** The text's place in the field, in the middle of its shape as the canvas draws it. */
  function fieldStyle(field: Field): CSSProperties {
    const lines = Math.max(st.typed.split('\n').length, 1);
    const line = field.size * 1.3;
    const height = Math.min(lines * line, Math.max(field.h, line));
    const top = field.y + (field.h - height) / 2;
    const width = (text: string) => measure(text, field.size);
    const longest = Math.max(0, ...st.typed.split('\n').map(width));
    const widest = Math.max(0, ...st.typed.split(/\s+/).map(width));
    const inner = Math.max(field.w, Math.min(longest, Math.max(field.w, LEAST_FIELD)), widest) + CARET_ROOM;
    const left = field.align === 'left' ? field.x : field.align === 'right' ? field.x + field.w - inner : field.x + (field.w - inner) / 2;
    return { left, top, width: inner, height, fontSize: field.size, lineHeight: `${line}px`, textAlign: field.align };
  }

  // The commands the menus and the keys share.
  function pickTool(id: string) {
    void finishWriting();
    if (editor.set_tool(id)) refresh();
  }

  function copy(cut: boolean): string | null {
    const text = editor.copy(cut) ?? null;
    if (text) copied.current = text;
    refresh();
    return text;
  }

  async function copyToClipboard(cut: boolean) {
    const text = copy(cut);
    if (!text) return;
    // The page keeps its own copy when the browser refuses the clipboard, so the menu's paste still works.
    await navigator.clipboard.writeText(text).catch((error: unknown) => console.warn(error));
  }

  async function pasteFromClipboard() {
    const text = await navigator.clipboard.readText().catch(() => copied.current);
    editor.paste(text || copied.current);
    refresh();
  }

  function act(name: string) {
    editor.act(name);
    refresh();
  }

  function showInspector(shown: boolean) {
    st.inspector = shown;
    render();
  }

  function set(name: string, value: string) {
    if (editor.set(name, value)) refresh();
  }

  /** Runs one of the core's commands; a text it answers with is a link to open or a copy for the clipboard. */
  function command(name: string, arg = ''): string | undefined {
    const answer = editor.command(name, arg);
    refresh();
    return answer;
  }

  useEffect(() => {
    const target = host.current;
    const paper = canvas.current;
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      st.size = { w: entry.contentRect.width, h: entry.contentRect.height };
      editor.set_room(st.size.w, st.size.h, 0, 0);
      refresh();
    });
    if (target) observer.observe(target);
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const at = local(event);
      const scale = event.deltaMode === 1 ? LINE : event.deltaMode === 2 ? st.size.h : 1;
      editor.wheel(at.x, at.y, event.deltaX * scale, event.deltaY * scale, event.shiftKey, event.ctrlKey || event.metaKey);
      refresh();
    };
    paper?.addEventListener('wheel', wheel, { passive: false });
    const keyDown = (event: KeyboardEvent) => {
      if (typingIn(event.target) || event.isComposing) return;
      const ctrl = event.ctrlKey || event.metaKey;
      if (event.key === ' ') {
        event.preventDefault();
        if (!event.repeat) editor.space(true);
        return;
      }
      // Copy, cut and paste arrive as the browser's clipboard events below.
      if (ctrl && ['c', 'x', 'v'].includes(event.key.toLowerCase())) return;
      const answer = editor.key(event.key, event.shiftKey, ctrl, event.altKey);
      if (!answer) return;
      event.preventDefault();
      refresh();
      if (answer === 'write') void startWriting(true);
    };
    const keyUp = (event: KeyboardEvent) => {
      if (event.key === ' ') editor.space(false);
    };
    const copyEvent = (cut: boolean) => (event: ClipboardEvent) => {
      if (typingIn(event.target)) return;
      const text = copy(cut);
      if (!text) return;
      event.preventDefault();
      event.clipboardData?.setData('text/plain', text);
    };
    const copying = copyEvent(false);
    const cutting = copyEvent(true);
    const pasting = (event: ClipboardEvent) => {
      if (typingIn(event.target)) return;
      event.preventDefault();
      editor.paste(event.clipboardData?.getData('text/plain') || copied.current);
      refresh();
    };
    window.addEventListener('keydown', keyDown);
    window.addEventListener('keyup', keyUp);
    document.addEventListener('copy', copying);
    document.addEventListener('cut', cutting);
    document.addEventListener('paste', pasting);
    const fonts = () => redraw();
    document.fonts.addEventListener('loadingdone', fonts);
    return () => {
      observer.disconnect();
      paper?.removeEventListener('wheel', wheel);
      window.removeEventListener('keydown', keyDown);
      window.removeEventListener('keyup', keyUp);
      document.removeEventListener('copy', copying);
      document.removeEventListener('cut', cutting);
      document.removeEventListener('paste', pasting);
      document.fonts.removeEventListener('loadingdone', fonts);
      cancelAnimationFrame(frame.current);
    };
    // The owner keys the desk by the file it edits, so one desk only ever has one editor.
  }, []);

  useEffect(() => {
    refresh();
  }, [dark]);

  const overlay = st.overlay;
  const status = overlay?.status;
  const groups = [0, 1, 2].map((group) => rail.current.filter((tool) => tool.group === group)).filter((tools) => tools.length > 0);
  const one = (overlay?.selected ?? 0) > 0;

  return (
    <TooltipProvider>
      <div className="grid h-full grid-rows-[44px_minmax(0,1fr)_28px] bg-[var(--chrome)] font-['Inter','Geist',system-ui,sans-serif] text-[13px] text-foreground select-none">
        <header className="flex min-w-0 items-center gap-3 border-b border-border px-3">
          <Tooltip>
            <TooltipTrigger asChild>
              <button className="grid size-7 place-items-center rounded-md text-foreground transition-colors duration-[120ms] hover:bg-accent" aria-label={tr('phone.back')} onClick={() => void finishWriting().then(onClose)}>
                <Icon svg={deskIcons.mark} size={18} />
              </button>
            </TooltipTrigger>
            <TooltipContent side="bottom">{tr('phone.back')}</TooltipContent>
          </Tooltip>
          <Tabs value="open">
            <TabsList>
              <TabsTrigger value="open" className="group">
                <span className="font-mono text-[11px] tracking-wide text-faint uppercase">{tr(`shell.chip.${overlay?.diagram ?? ''}`)}</span>
                <span className="truncate">{overlay?.title ?? ''}</span>
                <span
                  role="button"
                  tabIndex={-1}
                  aria-label={tr('menu.close_tab')}
                  className="grid size-4 place-items-center rounded-sm text-muted-foreground hover:bg-pressed"
                  onClick={(event) => {
                    event.stopPropagation();
                    void finishWriting().then(onClose);
                  }}
                >
                  {editor.dirty() && <i className="size-1.5 rounded-full bg-current group-hover:hidden" />}
                  <span className={cn(editor.dirty() && 'hidden group-hover:block')}>
                    <Icon svg={deskIcons.close} size={12} />
                  </span>
                </span>
              </TabsTrigger>
            </TabsList>
          </Tabs>
        </header>

        <div className="relative flex min-h-0 min-w-0">
          <nav className="flex w-12 flex-none flex-col items-center overflow-y-auto border-r border-border py-2 [scrollbar-width:none]" aria-label={tr('tools.label.select')}>
            {groups.map((tools, i) => (
              <div key={i} className="flex flex-col items-center gap-1">
                {i > 0 && <hr className="my-2 h-px w-6 border-0 bg-border" />}
                {tools.map((tool) => (
                  <Tooltip key={tool.id}>
                    <TooltipTrigger asChild>
                      <button
                        aria-label={tool.label}
                        aria-pressed={overlay?.tool === tool.id}
                        className="grid size-8 place-items-center rounded-md text-muted-foreground transition-colors duration-[120ms] hover:bg-accent hover:text-foreground aria-pressed:bg-recessed aria-pressed:text-foreground"
                        onClick={() => pickTool(tool.id)}
                      >
                        <svg viewBox="0 0 18 18" className="size-[18px] fill-none stroke-current stroke-[1.5] [stroke-linecap:round] [stroke-linejoin:round]" aria-hidden="true">
                          {tool.marks.map((mark, j) => (
                            <path key={j} d={pathOf(mark)} className={cn(mark.fill && 'fill-current')} />
                          ))}
                          {tool.cue && (
                            <text x="9" y="11.5" textAnchor="middle" className="fill-current stroke-0 font-mono text-[6px]">
                              {tool.cue}
                            </text>
                          )}
                        </svg>
                      </button>
                    </TooltipTrigger>
                    <TooltipContent side="right">
                      {tool.label}
                      {tool.key && <span className="font-mono text-faint">{tool.key.toUpperCase()}</span>}
                    </TooltipContent>
                  </Tooltip>
                ))}
              </div>
            ))}
          </nav>

          <ContextMenu
            onOpenChange={(open) => {
              if (open) void finishWriting();
            }}
          >
            <ContextMenuTrigger asChild>
              <div className="relative min-w-0 flex-1 overflow-hidden" ref={host}>
                <canvas
                  ref={canvas}
                  className="absolute inset-0 size-full touch-none"
                  style={{ cursor: overlay?.cursor ?? 'default' }}
                  onPointerDown={pointerDown}
                  onPointerMove={pointerMove}
                  onPointerUp={pointerUp}
                  onPointerCancel={pointerUp}
                  onPointerLeave={pointerLeave}
                />
                {overlay?.empty && !st.field && (
                  <p className="pointer-events-none absolute inset-0 m-0 grid place-items-center text-base font-medium text-foreground">
                    {tr(`canvas.empty_title.${overlay.diagram}`)}
                  </p>
                )}
                {st.field && (
                  <textarea
                    ref={textarea}
                    className="absolute m-0 resize-none overflow-hidden border-0 bg-transparent px-1 py-0 font-['Inter',sans-serif] text-foreground outline-none"
                    value={st.typed}
                    style={fieldStyle(st.field)}
                    rows={1}
                    aria-label={st.field.kind}
                    onChange={(event) => follow(event.currentTarget.value)}
                    onBlur={() => void finishWriting()}
                    onKeyDown={(event) => {
                      if (event.key === 'Escape' || (event.key === 'Enter' && (event.ctrlKey || event.metaKey))) {
                        event.preventDefault();
                        void finishWriting();
                      }
                    }}
                  />
                )}
              </div>
            </ContextMenuTrigger>
            <ContextMenuContent>
              {one ? (
                <>
                  <ContextMenuItem onSelect={() => void startWriting()}>
                    {tr('menu.rename')}
                    <ContextMenuShortcut>F2</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuItem onSelect={() => showInspector(true)}>
                    {tr('menu.properties')}
                  </ContextMenuItem>
                  <ContextMenuSeparator />
                  <ContextMenuItem onSelect={() => void copyToClipboard(true)}>
                    {tr('menu.cut')}
                    <ContextMenuShortcut>Ctrl X</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuItem onSelect={() => void copyToClipboard(false)}>
                    {tr('menu.copy')}
                    <ContextMenuShortcut>Ctrl C</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuItem onSelect={() => act('duplicate')}>
                    {tr('menu.duplicate')}
                    <ContextMenuShortcut>Ctrl D</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuSeparator />
                  <ContextMenuItem onSelect={() => act('front')}>{tr('phone.to_front')}</ContextMenuItem>
                  <ContextMenuItem onSelect={() => act('back')}>{tr('phone.to_back')}</ContextMenuItem>
                  <ContextMenuSeparator />
                  <ContextMenuItem className="text-[var(--danger)]" onSelect={() => act('delete')}>
                    {tr('menu.delete')}
                    <ContextMenuShortcut>Del</ContextMenuShortcut>
                  </ContextMenuItem>
                </>
              ) : (
                <>
                  <ContextMenuItem onSelect={() => void pasteFromClipboard()}>
                    {tr('menu.paste')}
                    <ContextMenuShortcut>Ctrl V</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuItem
                    onSelect={() => {
                      editor.select_all();
                      refresh();
                    }}
                  >
                    {tr('menu.select_all')}
                    <ContextMenuShortcut>Ctrl A</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuSeparator />
                  <ContextMenuItem disabled={!overlay?.canUndo} onSelect={() => editor.undo() && refresh()}>
                    {tr('menu.undo')}
                    <ContextMenuShortcut>Ctrl Z</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuItem disabled={!overlay?.canRedo} onSelect={() => editor.redo() && refresh()}>
                    {tr('menu.redo')}
                    <ContextMenuShortcut>Ctrl Y</ContextMenuShortcut>
                  </ContextMenuItem>
                  <ContextMenuItem
                    onSelect={() => {
                      editor.fit();
                      refresh();
                    }}
                  >
                    {tr('menu.fit')}
                  </ContextMenuItem>
                </>
              )}
            </ContextMenuContent>
          </ContextMenu>

          {st.inspector ? (
            <>
              <aside className="flex w-80 flex-none flex-col border-l border-border bg-[var(--chrome)]" aria-label={tr('side.properties')}>
                <div className="flex h-9 flex-none items-center justify-between border-b border-border pr-1.5 pl-3 text-[13px] font-semibold">
                  {tr('side.properties')}
                  <PanelButton label={tr('side.properties')} icon={deskIcons.panelClose} onClick={() => showInspector(false)} />
                </div>
                <div className="min-h-0 flex-1 overflow-y-auto select-text">{st.props && <Inspector props={st.props} sections={st.sections} palettes={palettes} onSet={set} onCommand={(name, arg) => void command(name, arg)} />}</div>
              </aside>
              <div className="flex w-10 flex-none flex-col items-center border-l border-border py-2">
                <PanelButton label={tr('side.properties')} icon={deskIcons.sliders} pressed onClick={() => showInspector(false)} />
              </div>
            </>
          ) : (
            <div className="absolute top-2 right-3">
              <PanelButton label={tr('side.properties')} icon={deskIcons.panelOpen} onClick={() => showInspector(true)} />
            </div>
          )}
        </div>

        <footer className="flex min-w-0 items-center gap-4 border-t border-border px-3 text-xs text-muted-foreground">
          <span>{status?.kind}</span>
          {status?.selected && <span className="truncate">{status.selected}</span>}
          <span className="flex-1" />
          {status?.said && (
            <span role="status" className={cn('truncate', status.said.tone === 'error' && 'text-[var(--danger)]', status.said.tone === 'ok' && 'text-foreground')}>
              {status.said.text}
            </span>
          )}
          <span>{status?.count}</span>
          <span className="flex items-center gap-1">
            <Icon svg={deskIcons.magnet} size={12} />
            {tr('shell.snap_on')}
          </span>
          <span className="w-10 text-right font-mono">{Math.round((status?.zoom ?? 1) * 100)}%</span>
        </footer>
      </div>
    </TooltipProvider>
  );
}
