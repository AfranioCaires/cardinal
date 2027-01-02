import { Fragment, useEffect, useLayoutEffect, useReducer, useRef, useState, type ComponentProps, type CSSProperties, type MutableRefObject, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { closeFocus } from '@/components/ui/focus';
import { FitIcon as Icon } from './FitIcon';
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from '@/components/ui/context-menu';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { actionOf, keysOf, primaryAction, themeOf, type Shape } from '../core';
import { tr } from '../i18n';
import { Images, paint, type View } from '../painter';
import { Editor as Core } from '../../core/cardinal_web.js';
import type { DeskOverlay, DiagramProps, Editor, Field, Menu, Palettes, Properties as Props, RailTool, Sections } from '../board/editor';
import { FormatBar } from './FormatBar';
import { DiagramInspector, Inspector } from './Inspector';
import { FindBar } from './FindBar';
import { Minimap } from './Minimap';
import { Compare } from './Compare';
import { Review } from './Review';
import { Drawer, DRAWER_W, LIBRARY_KEY, pushRecentIcon, storedLibrary, type DrawerName } from './Drawers';
import { CheckPanelView, CommentsPanel, LayersPanel, SqlPanelView, TextPanelView } from './SidePanels';
import { svgToPng } from './picture';
import { FrameMeter, frameDrawn } from './FrameMeter';
import { PROJECT_W, ProjectPanel, type ProjectMode } from './ProjectPanel';
import { deskIcons } from './icons';
import { SETTINGS_EVENT, saveGroupSetting, saveSetting, storedGroup, storedSetting } from '../files/store';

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
/** Seconds between the backups of an edited file, as the desktop's default autosave. */
const BACKUP_SECS = 20;
/** The accessibility preferences the desk draws with, as the settings window stores them. */
const ACCESS = { color_vision: 'standard', thick_lines: false, motion: 'system' };
/** How much wider the rail is with the tools' names, as the desktop's 212 px against 48 px. */
const RAIL_GROWTH = 164;
const RAIL_W = 48;
/** The minimap's width and its margin from the canvas's edges, which the meter and the floating bar keep clear of. */
const MINIMAP_W = 112;
const OVERLAY = 12;
const SIDE_KEY = 'cardinal/desk-side';
const GROUP_HEADINGS = ['shell.tools_navigate', 'shell.tools_elements', 'shell.tools_connect'];

/** The preferences of the settings window the desk follows. */
interface Prefs {
  background: string;
  minimap: boolean;
  /** `system`, `reduce` or `full`. */
  motion: string;
  backupSecs: number;
  /** The tools float in a bar at the bottom of the canvas instead of the rail. */
  floatingTools: boolean;
  frameMeter: boolean;
}

function storedPrefs(): Prefs {
  return {
    background: storedSetting('background', 'dots'),
    minimap: !storedSetting('hide_minimap', false),
    motion: storedGroup('accessibility', ACCESS).motion,
    backupSecs: storedSetting('autosave_secs', BACKUP_SECS),
    floatingTools: storedSetting('floating_tools', false),
    frameMeter: storedSetting('frame_meter', false),
  };
}

/** Makes the core draw and snap as the settings ask. */
function applyToCore(editor: Editor) {
  const access = storedGroup('accessibility', ACCESS);
  editor.set_access(access.thick_lines, access.color_vision);
  editor.set_snap(!storedSetting('snap_off', false));
}

/** What the rail offers past the tools. */
interface RailExtras {
  organize: boolean;
  presets: [string, string][];
  preset: string;
}

/** A box drawn the way each style preset draws shapes, as the desktop's appearance cards (shell/appearance.rs). */
const PRESET_SAMPLES: Record<string, CSSProperties> = {
  standard: { background: 'var(--accent)', border: '1px solid var(--ink)' },
  pastel: { background: 'color-mix(in srgb, var(--accent) 40%, var(--sheet))', border: '1px solid color-mix(in srgb, var(--accent) 80%, var(--sheet))' },
  bold: { background: 'color-mix(in srgb, var(--accent) 82%, var(--ink))', border: '2px solid var(--ink)' },
  outline: { background: 'transparent', border: '1.5px solid color-mix(in srgb, var(--accent) 55%, var(--ink))' },
  shadow: { background: 'var(--accent)', border: '1px solid var(--ink)', boxShadow: '0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)' },
  watercolor: { background: 'color-mix(in srgb, color-mix(in srgb, var(--accent) 75%, var(--sheet)) 55%, transparent)', border: '1px solid color-mix(in srgb, var(--accent) 60%, transparent)' },
};
const PANEL_ICONS: Record<string, string> = {
  properties: deskIcons.sliders,
  layers: deskIcons.layers,
  comments: deskIcons.comments,
  sql: deskIcons.database,
  check: deskIcons.shield,
  text: deskIcons.fileCode,
};
const STATUS_BUTTON = 'flex h-5 items-center gap-1 rounded-md px-1.5 transition-colors duration-[120ms] hover:bg-accent';

let measurer: CanvasRenderingContext2D | null = null;

function measure(text: string, size: number): number {
  measurer ??= document.createElement('canvas').getContext('2d');
  if (!measurer) return 0;
  measurer.font = `${size}px Inter, sans-serif`;
  return measurer.measureText(text).width;
}

/** The size and shift of a rail glyph in its slot, as the desktop draws it. */
function railFit([side, dx, dy]: [number, number, number]): CSSProperties {
  return { width: side, height: side, transform: `translate(${dx}px, ${dy}px)` };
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
  diagram: DiagramProps | null;
  field: Field | null;
  typed: string;
  /** The side panel shown, or none while the side area is hidden, and the one to bring back. */
  panel: string | null;
  lastPanel: string;
  wideRail: boolean;
  prefs: Prefs;
  /** The find bar while it is open: whether Ctrl+H asked for its replace row, and how many times it was asked for. */
  find: { replacing: boolean; opened: number } | null;
  /** The drawer opened from the rail, shown while the diagram's kind offers it. */
  drawer: DrawerName | null;
  /** Whether the style presets show beside the rail. */
  appearance: boolean;
  menu: Menu | null;
  /** Where the canvas menu was opened, for what it inserts there. */
  menuAt: { x: number; y: number };
  /** Counts the edits, so the side panels ask the core again only when the diagram may have changed. */
  changes: number;
  /** Counts the quick actions asked for, each opening the format bar's first colour. */
  quick: number;
  backupAt: number | null;
  /** The last press of the mouse, to count double clicks. */
  last: { x: number; y: number; at: number; button: number; clicks: number } | null;
  project: ProjectMode;
  projectWidth: number;
}

function PanelButton({ label, icon, pressed = false, onClick }: { label: string; icon: string; pressed?: boolean; onClick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          aria-label={label}
          aria-pressed={pressed}
          className="grid size-7 place-items-center rounded-md text-muted-foreground transition-colors duration-[120ms] hover:bg-accent hover:text-foreground aria-pressed:bg-[var(--selected)] aria-pressed:text-foreground"
          onClick={onClick}
        >
          <Icon svg={icon} size={16} />
        </button>
      </TooltipTrigger>
      <TooltipContent side="left">{label}</TooltipContent>
    </Tooltip>
  );
}

function RailButton({ label, tip, icon, wide = false, pressed, side = 'right', onClick }: { label: string; tip?: string; icon: string; wide?: boolean; pressed?: boolean; side?: 'right' | 'top'; onClick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          aria-label={label}
          aria-pressed={pressed}
          className={cn(
            'flex flex-none items-center rounded-md transition-colors duration-[120ms] hover:bg-accent hover:text-foreground aria-pressed:bg-[var(--selected)] aria-pressed:text-foreground',
            wide ? 'h-8 w-full gap-1 px-2 text-muted-foreground' : 'size-7 justify-center text-foreground',
          )}
          onClick={onClick}
        >
          <Icon svg={icon} size={wide ? 15 : 16} />
          {wide && <span className="truncate text-[12.5px]">{label}</span>}
        </button>
      </TooltipTrigger>
      <TooltipContent side={side}>{tip ?? label}</TooltipContent>
    </Tooltip>
  );
}

/** The size in pixels of image file `file`, or nothing when the browser cannot draw it. */
function pixelsOf(file: File): Promise<[number, number] | null> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(file);
    const image = new Image();
    image.onload = () => {
      URL.revokeObjectURL(url);
      resolve([image.naturalWidth, image.naturalHeight]);
    };
    image.onerror = () => {
      URL.revokeObjectURL(url);
      resolve(null);
    };
    image.src = url;
  });
}

/** One entry of the rail past the tools: an icon with its name and shortcut when the rail is wide. */
function RailEntry({ label, icon, keys, wide, pressed = false, ...rest }: { label: string; icon: string; keys?: string; wide: boolean; pressed?: boolean } & ComponentProps<'button'>) {
  return (
    <button
      {...rest}
      aria-label={label}
      aria-pressed={pressed}
      className={cn(
        'flex flex-none items-center rounded-md text-muted-foreground transition-colors duration-[120ms] hover:bg-accent hover:text-foreground aria-pressed:bg-[var(--selected)] aria-pressed:text-foreground',
        wide ? 'h-8 w-full gap-1 px-2' : 'size-8 justify-center',
      )}
    >
      <Icon svg={icon} size={wide ? 15 : 16} />
      {wide && (
        <>
          <span className="min-w-0 flex-1 truncate text-left text-[12.5px]">{label}</span>
          {keys && <span className="flex h-[18px] flex-none items-center rounded-[4px] border border-[var(--hairline)] px-1 text-[11px] leading-[14px] text-faint">{keys}</span>}
        </>
      )}
    </button>
  );
}

function storedProject(): ProjectMode {
  const mode = storedSetting<string>('project_panel', 'closed');
  return mode === 'open' || mode === 'pinned' ? mode : 'closed';
}

function download(name: string, blob: Blob) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/**
 * The desktop editor. The callbacks open what the rest of the app offers: the project's documents, settings, the command palette
 * and the file picker; a hint or button for one that is not given is left out. `onBackup` keeps the edited file.
 * `titleBar`, when given, draws the title bar's row in place of the desk's own tab; it is called on every draw.
 */
export function Desk({
  editor,
  dark,
  onClose,
  onBackup,
  onItem,
  onSettings,
  onCommands,
  onOpen,
  titleBar,
  control,
  pictures,
}: {
  editor: Editor;
  dark: boolean;
  onClose: () => void;
  onBackup?: () => void;
  /** Opens document or presentation `id` of the file, which the desk does not show. */
  onItem?: (id: string, kind: string) => void;
  onSettings?: () => void;
  onCommands?: () => void;
  onOpen?: () => void;
  titleBar?: () => ReactNode;
  /** Filled with a function that runs a core command for the shell's palette, or `panel:<name>` to show or hide a side panel. */
  control?: MutableRefObject<((name: string, arg?: string) => string | undefined) | null>;
  /** Filled with the rail's picture insertion, for images the shell receives by drop or paste. */
  pictures?: MutableRefObject<((files: File[]) => void) | null>;
}) {
  const [, render] = useReducer((count: number) => count + 1, 0);
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const textarea = useRef<HTMLTextAreaElement>(null);
  const pictureInput = useRef<HTMLInputElement>(null);
  const state = useRef<State>({
    size: { w: 0, h: 0 },
    overlay: null,
    props: null,
    sections: null,
    diagram: null,
    field: null,
    typed: '',
    // The desktop starts with the side area hidden until it is opened.
    panel: localStorage.getItem(SIDE_KEY) === 'hidden' ? null : localStorage.getItem(SIDE_KEY),
    lastPanel: 'properties',
    wideRail: storedSetting<string>('tool_rail', 'compact') === 'wide',
    prefs: storedPrefs(),
    find: null,
    drawer: null,
    appearance: false,
    menu: null,
    menuAt: { x: 0, y: 0 },
    changes: 0,
    quick: 0,
    backupAt: null,
    last: null,
    project: storedProject(),
    projectWidth: Math.min(420, Math.max(200, storedGroup('side_widths', { project: PROJECT_W }).project)),
  });
  const st = state.current;
  useState(() => {
    applyToCore(editor);
    editor.seed_dialect(storedSetting('sql_dialect', ''));
  });
  const lintCache = useRef<{ changes: number; count: number; errors: boolean } | null>(null);
  const darkNow = useRef(dark);
  darkNow.current = dark;
  const rail = useRef<{ kind: string | undefined; tools: RailTool[]; drawers: DrawerName[] }>({ kind: undefined, tools: [], drawers: [] });
  // A model converted or picked in the project can be of another kind, with other tools.
  if (rail.current.tools.length === 0 || rail.current.kind !== state.current.overlay?.diagram) {
    rail.current = { kind: state.current.overlay?.diagram, tools: JSON.parse(editor.rail()), drawers: JSON.parse(editor.drawers()) };
  }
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

  /** Reads what the core shows; `moved` when only the pointer or the view moved, so the panels need not ask again. */
  function refresh(moved = false) {
    st.overlay = JSON.parse(editor.desk_overlay(darkNow.current));
    st.props = JSON.parse(editor.properties(darkNow.current));
    const picked = (st.props?.count ?? 0) > 0;
    st.sections = picked ? JSON.parse(editor.sections(darkNow.current)) : null;
    if (!moved) {
      st.changes += 1;
      st.diagram = picked ? null : JSON.parse(editor.diagram_props());
    }
    redraw();
    render();
  }

  function redraw() {
    if (!frame.current) frame.current = requestAnimationFrame(draw);
  }

  function draw() {
    const began = performance.now();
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
    if (st.prefs.background === 'dots') dots(ctx, view, isDark);
    else if (st.prefs.background === 'grid') lines(ctx, view, isDark);
    if (!images.current) return;
    const shapes: Shape[] = JSON.parse(editor.scene(isDark));
    paint(ctx, shapes, view, images.current);
    if (st.overlay) paint(ctx, st.overlay.shapes, view, images.current);
    if (st.prefs.frameMeter) frameDrawn(began);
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

  /** The line grid of the canvas, at 55% of the dots' colour as the desktop draws it (canvas/grid.rs). */
  function lines(ctx: CanvasRenderingContext2D, view: View, isDark: boolean) {
    let step = 20;
    while (step * view.zoom < 12) step *= 2;
    const gap = step * view.zoom;
    const x0 = ((view.ox % gap) + gap) % gap;
    const y0 = ((view.oy % gap) + gap) % gap;
    ctx.fillStyle = isDark ? 'rgb(42 42 42 / 0.55)' : 'rgb(212 212 212 / 0.55)';
    for (let x = x0; x < st.size.w; x += gap) ctx.fillRect(x, 0, 1, st.size.h);
    for (let y = y0; y < st.size.h; y += gap) ctx.fillRect(0, y, st.size.w, 1);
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
    refresh(event.buttons === 0);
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

  /** Errors and warnings of a data model, for the canvas badge; validated again only after an edit. */
  function lintCount(wanted: boolean): { count: number; errors: boolean } {
    if (!wanted) return { count: 0, errors: false };
    if (lintCache.current?.changes !== st.changes) {
      const found: { severity: string; findings: unknown[] }[] = JSON.parse(editor.check()).groups;
      const count = found.filter((group) => group.severity !== 'hint').reduce((sum, group) => sum + group.findings.length, 0);
      lintCache.current = { changes: st.changes, count, errors: found.some((group) => group.severity === 'error') };
    }
    return lintCache.current;
  }

  function showPanel(panel: string | null) {
    st.panel = panel;
    if (panel) st.lastPanel = panel;
    localStorage.setItem(SIDE_KEY, panel ?? 'hidden');
    render();
  }

  /** Opens or closes the tools' names, moving the view by the change in width so the diagram stays put. */
  function wideRail(wide: boolean) {
    if (wide === st.wideRail) return;
    if (!st.prefs.floatingTools) editor.pan(wide ? -RAIL_GROWTH : RAIL_GROWTH, 0);
    st.wideRail = wide;
    saveSetting('tool_rail', wide ? 'wide' : 'compact');
    render();
  }

  /** The width the rail takes: none while the tools float. */
  function railWidth(prefs = st.prefs): number {
    if (prefs.floatingTools) return 0;
    return st.wideRail ? RAIL_W + RAIL_GROWTH : RAIL_W;
  }

  /** The width the pinned project panel takes beside the rail: none while it floats or is closed. */
  function projectColumn(): number {
    return st.project === 'pinned' ? st.projectWidth : 0;
  }

  /** Shows the project panel as `mode`, moving the view by the change in width so the diagram stays put. */
  function setProject(mode: ProjectMode) {
    const before = projectColumn();
    st.project = mode;
    editor.pan(before - projectColumn(), 0);
    saveSetting('project_panel', mode);
    refresh();
  }

  function projectWidth(width: number, done: boolean) {
    const before = projectColumn();
    st.projectWidth = width;
    editor.pan(before - projectColumn(), 0);
    if (done) saveGroupSetting('side_widths', 'project', width);
    refresh(true);
  }

  function toggleProject() {
    void finishWriting();
    setProject(st.project === 'closed' ? 'open' : 'closed');
  }

  /** Writes `text` to the clipboard; the core already said what it copied. */
  function clip(text: string | undefined) {
    if (text) void navigator.clipboard.writeText(text).catch((error: unknown) => console.warn(error));
  }

  async function copyPicture(all: boolean) {
    const svg = command(all ? 'svgAll' : 'svg');
    if (!svg) return;
    const png = svgToPng(svg);
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]).catch((error: unknown) => console.warn(error));
  }

  async function exportSelection() {
    const svg = command('svg');
    if (!svg) return;
    download(`${st.overlay?.title || 'diagram'}.png`, await svgToPng(svg));
  }

  function openLink() {
    const address = command('openLink');
    if (address) window.open(address, '_blank', 'noopener');
    const paper = editor.take_opening();
    if (paper) void finishWriting().then(() => onItem?.(paper, 'paper'));
  }

  function saveToLibrary() {
    // A library the page cannot read is started again rather than lost with the new item.
    const items = storedLibrary();
    const item = command('libraryItem', String(items.length + 1));
    if (!item) return;
    localStorage.setItem(LIBRARY_KEY, JSON.stringify([...items, JSON.parse(item)]));
    refresh();
  }

  function shownDrawer(): DrawerName | null {
    return st.drawer && rail.current.drawers.includes(st.drawer) ? st.drawer : null;
  }

  /** Opens `name`, or closes it when it is open, panning the view by the change in width so the diagram stays put. */
  function toggleDrawer(name: DrawerName, open = st.drawer !== name) {
    const before = shownDrawer() !== null;
    st.drawer = open ? name : null;
    const after = shownDrawer() !== null;
    const shift = (Number(after) - Number(before)) * DRAWER_W;
    if (shift) editor.pan(-shift, 0);
    if (!after) editor.cancel_pick_service();
    refresh();
  }

  function pickService(id: number) {
    editor.pick_service(id);
    toggleDrawer('icons', true);
  }

  function insertIcon(id: string) {
    const made = editor.insert_icon(id);
    if (made) pushRecentIcon(id);
    refresh();
    if (made) void startWriting();
  }

  function insertFromLibrary(text: string, index: number) {
    if (editor.insert_library(text, index)) refresh();
  }

  async function insertPictures(files: File[]) {
    for (const file of files) {
      const pixels = await pixelsOf(file);
      const bytes = new Uint8Array(await file.arrayBuffer());
      editor.insert_picture(file.name, bytes, pixels?.[0] ?? 0, pixels?.[1] ?? 0);
    }
    refresh();
  }

  function insertHere(tool: string) {
    if (editor.insert_at(tool, st.menuAt.x, st.menuAt.y)) refresh();
  }

  function backup() {
    if (!onBackup || !editor.dirty()) return;
    onBackup();
    st.backupAt = Date.now();
    render();
  }

  function set(name: string, value: string) {
    if (editor.set(name, value)) refresh();
  }

  function editField(op: string, value = '') {
    if (editor.edit_field(op, value)) refresh();
  }

  /** Runs one of the core's commands; a text it answers with is a link to open or a copy for the clipboard. */
  function command(name: string, arg = ''): string | undefined {
    const answer = editor.command(name, arg);
    refresh();
    return answer;
  }

  /** The title bar's main action, Ctrl+Enter: the review of the conversion to a logical model, or the SQL panel. */
  function primary() {
    const action = primaryAction(st.overlay?.diagram ?? '');
    if (action === 'sql') showPanel(st.panel === 'sql' ? null : 'sql');
    else if (action === 'toLogical') {
      editor.open_review();
      refresh();
    }
  }

  function openFind(replacing: boolean) {
    st.find = { replacing, opened: (st.find?.opened ?? 0) + 1 };
    render();
  }

  function closeFind() {
    st.find = null;
    editor.close_find();
    refresh();
  }

  if (pictures) pictures.current = (files) => void insertPictures(files);
  if (control) {
    control.current = (name, arg = '') => {
      if (name === 'primary') {
        primary();
        return undefined;
      }
      if (name === 'primary_label') return editor.reviewing() || editor.comparing() ? undefined : editor.primary_label(st.panel === 'sql');
      if (name === 'find' || name === 'replace') {
        openFind(name === 'replace');
        return undefined;
      }
      if (name === 'compare') {
        void finishWriting();
        if (editor.open_compare()) refresh();
        return undefined;
      }
      if (name === 'project') {
        toggleProject();
        return undefined;
      }
      if (name === 'views') return editor.views();
      if (name === 'view') {
        editor.set_view(arg);
        refresh();
        return undefined;
      }
      if (name === 'removeView') {
        editor.remove_view();
        refresh();
        return undefined;
      }
      const panel = name.startsWith('panel:') ? name.slice('panel:'.length) : null;
      if (panel === null) return command(name, arg);
      showPanel(st.panel === panel ? null : panel);
      return undefined;
    };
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
      refresh(true);
    };
    paper?.addEventListener('wheel', wheel, { passive: false });
    const keyDown = (event: KeyboardEvent) => {
      if (typingIn(event.target) || event.isComposing || editor.reviewing() || editor.comparing()) return;
      if (event.key === ' ') {
        event.preventDefault();
        if (!event.repeat) editor.space(true);
        return;
      }
      // The shortcuts of the desktop's keymap that the page runs; the core's key handler takes the rest.
      const selected = (st.overlay?.selected ?? 0) > 0;
      const action = actionOf(event);
      const pageRuns: Record<string, () => void> = {
        PrimaryAction: primary,
        Find: () => openFind(false),
        Replace: () => openFind(true),
        Palette: () => onCommands?.(),
        OpenFile: () => onOpen?.(),
        OpenSettings: () => onSettings?.(),
        Organize: () => command('organize'),
        ToggleToolNames: () => wideRail(!st.wideRail),
        ProjectPanel: toggleProject,
        FrameMeter: () => saveSetting('frame_meter', !st.prefs.frameMeter || undefined),
      };
      const selectionRuns: Record<string, () => void> = {
        CopyImage: () => void copyPicture(false),
        CopyStyle: () => command('copyStyle'),
        PasteStyle: () => command('pasteStyle'),
        LockSel: () => command(JSON.parse(editor.menu()).locked ? 'unlock' : 'lock'),
        ExportPng: () => void exportSelection(),
      };
      const run = pageRuns[action] ?? (selected ? selectionRuns[action] : undefined);
      if (run) {
        event.preventDefault();
        run();
        return;
      }
      // Copy, cut and paste arrive as the browser's clipboard events below.
      if (['CopySel', 'CutSel', 'PasteSel'].includes(action)) return;
      const answer = editor.key(event.key, event.code ?? '', event.shiftKey, event.ctrlKey || event.metaKey, event.altKey);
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

  useEffect(() => {
    const timer = setInterval(backup, st.prefs.backupSecs * 1000);
    return () => clearInterval(timer);
  }, [st.prefs.backupSecs]);

  useEffect(() => {
    const follow = () => {
      const before = railWidth();
      st.prefs = storedPrefs();
      editor.pan(before - railWidth(), 0);
      applyToCore(editor);
      wideRail(storedSetting<string>('tool_rail', 'compact') === 'wide');
      refresh();
    };
    window.addEventListener(SETTINGS_EVENT, follow);
    return () => window.removeEventListener(SETTINGS_EVENT, follow);
  }, []);

  const overlay = st.overlay;
  const status = overlay?.status;
  const extras: RailExtras = JSON.parse(editor.rail_extras());
  const minimapShown = st.prefs.minimap && !!overlay?.minimap;
  /** What the floating bar keeps from the canvas's sides: clear of the minimap, and as far from the left edge. */
  const clear = minimapShown ? OVERLAY * 2 + MINIMAP_W : OVERLAY;
  const groups = [0, 1, 2].map((group) => rail.current.tools.filter((tool) => tool.group === group)).filter((tools) => tools.length > 0);
  const panels: string[] = JSON.parse(editor.side_panels());
  const shownPanel = st.panel === null ? null : panels.includes(st.panel) ? st.panel : 'properties';
  const lint = lintCount(panels.includes('sql') && shownPanel !== 'check');
  const backupAge = st.backupAt === null ? 0 : (Date.now() - st.backupAt) / 1000;
  const hints = (
    [
      [onCommands, keysOf('Palette'), tr('canvas.empty_commands')],
      [onOpen, keysOf('OpenFile'), tr('canvas.empty_open')],
      [onSettings, keysOf('OpenSettings'), tr('canvas.empty_settings')],
    ] as const
  )
    .filter(([given]) => given)
    .map(([, keys, label]) => [keys, label] as const);
  const onCommand = (name: string, arg?: string) => {
    const service = st.overlay?.bar?.offer.service ?? null;
    if (name === 'openLink') openLink();
    else if (name === 'servicePick') {
      if (service !== null) pickService(service);
    } else void command(name, arg);
  };

  function panelBody(name: string) {
    switch (name) {
      case 'layers':
        return <LayersPanel editor={editor} changes={st.changes} selected={overlay?.selected ?? 0} onChange={refresh} />;
      case 'comments':
        return <CommentsPanel editor={editor} changes={st.changes} onChange={refresh} />;
      case 'check':
        return <CheckPanelView editor={editor} changes={st.changes} onChange={refresh} />;
      case 'sql':
        return <SqlPanelView editor={editor} changes={st.changes} onChange={refresh} onSay={() => refresh()} />;
      case 'text':
        return <TextPanelView editor={editor} changes={st.changes} onChange={refresh} />;
      default:
        if (st.props && st.props.count > 0) {
          return <Inspector props={st.props} sections={st.sections} palettes={palettes} onSet={set} onCommand={onCommand} onField={editField} />;
        }
        return st.diagram && <DiagramInspector diagram={st.diagram} onSet={set} />;
    }
  }

  /** A row of the canvas menu as the desktop draws it: a 15 px icon slot, the label, each key of its shortcut capped. */
  function item(label: string, run: () => void, keys?: string, icon?: string, danger = false) {
    return (
      <ContextMenuItem key={label} className={cn('gap-x-1 pl-[4.75px]', danger && 'text-[var(--danger)]')} onSelect={run}>
        <span className="grid size-[15px] flex-none place-items-center text-muted-foreground">{icon && <Icon svg={icon} size={15} className={cn(danger && 'text-[var(--danger)]')} />}</span>
        {label}
        {keys && (
          <ContextMenuShortcut className="flex gap-1 pl-3">
            {keys.split(' ').map((key) => (
              <kbd key={key} className="grid h-5 min-w-5 place-items-center rounded-[4px] border border-[var(--hairline-strong)] bg-[var(--recessed)] px-1 font-mono text-[11px] leading-[14px] text-muted-foreground">
                {key}
              </kbd>
            ))}
          </ContextMenuShortcut>
        )}
      </ContextMenuItem>
    );
  }

  /** The canvas menu, as the desktop builds it (crates/cardinal/src/shell/appmenu/entries.rs) for what is under it. */
  function canvasMenu() {
    const menu = st.menu;
    if (!menu) return null;
    if (menu.locked) {
      return (
        <>
          {item(tr('menu.unlock'), () => command('unlock'), keysOf('LockSel'), deskIcons.lockOpen)}
          {item(tr('menu.copy_style'), () => command('copyStyle'), keysOf('CopyStyle'))}
        </>
      );
    }
    const style = (selected: boolean) => (
      <>
        {selected && item(tr('menu.copy_style'), () => command('copyStyle'), keysOf('CopyStyle'))}
        {selected && menu.styleCopied && item(tr('menu.paste_style'), () => command('pasteStyle'), keysOf('PasteStyle'))}
        {menu.styleCopied && item(tr('menu.apply_style_kind'), () => command('applyStyleKind'))}
      </>
    );
    if (menu.selected === 0) {
      const inserts = rail.current.tools.filter((tool) => !['select', 'hand', 'link', 'comment'].includes(tool.id));
      return (
        <>
          <ContextMenuSub>
            <ContextMenuSubTrigger className="gap-x-1 pl-[4.75px]">
              <span className="size-[15px] flex-none" />
              {tr('menu.insert_here')}</ContextMenuSubTrigger>
            <ContextMenuSubContent>{inserts.map((tool) => item(tool.label, () => insertHere(tool.id)))}</ContextMenuSubContent>
          </ContextMenuSub>
          {item(tr('menu.paste'), () => void pasteFromClipboard(), keysOf('PasteSel'))}
          {style(false)}
          <ContextMenuSeparator />
          {item(tr('menu.select_all'), () => (editor.select_all(), refresh()), keysOf('SelectAll'))}
          {item(tr('menu.organize'), () => command('organize'), keysOf('Organize'))}
          {item(tr('menu.fit'), () => (editor.fit(), refresh()), keysOf('ZoomFit'), deskIcons.maximize)}
          {item(tr('menu.copy_image_all'), () => void copyPicture(true), undefined, deskIcons.image)}
          {item(tr('menu.copy_svg_all'), () => clip(command('svgAll')))}
          {menu.anyLocked && item(tr('menu.unlock_all'), () => command('unlockAll'), undefined, deskIcons.lockOpen)}
        </>
      );
    }
    const single = menu.selected === 1;
    return (
      <>
        {single && item(tr('menu.rename'), () => void startWriting(), keysOf('Rename'), deskIcons.pencil)}
        {menu.quick && item(tr('menu.quick_actions'), () => ((st.quick += 1), render()))}
        {single && item(tr('menu.properties'), () => showPanel('properties'), undefined, deskIcons.sliders)}
        {single && menu.adds && item(tr(`menu.add_${menu.adds}`), () => insertHere(menu.adds ?? ''))}
        {single && item(tr('menu.connect'), () => command('connect'), undefined, deskIcons.link)}
        {single && menu.links.length > 0 && (
          <ContextMenuSub>
            <ContextMenuSubTrigger className="gap-x-1 pl-[4.75px]">
              <span className="size-[15px] flex-none" />
              {tr('menu.link')}</ContextMenuSubTrigger>
            <ContextMenuSubContent>{menu.links.map(([label, choice]) => item(label, () => set('linkTarget', String(choice))))}</ContextMenuSubContent>
          </ContextMenuSub>
        )}
        {single && menu.hasLink && item(tr('menu.open_link'), openLink)}
        {single && menu.hasLink && item(tr('menu.remove_link'), () => command('removeLink'))}
        <ContextMenuSeparator />
        {item(tr('menu.cut'), () => void copyToClipboard(true), keysOf('CutSel'))}
        {item(tr('menu.copy'), () => void copyToClipboard(false), keysOf('CopySel'), deskIcons.copy)}
        {item(tr('menu.copy_drawio'), () => clip(command('copyDrawio')), undefined, deskIcons.copy)}
        {item(tr('menu.copy_excalidraw'), () => clip(command('copyExcalidraw')), undefined, deskIcons.copy)}
        {item(tr('menu.copy_image'), () => void copyPicture(false), keysOf('CopyImage'), deskIcons.image)}
        {item(tr('menu.copy_svg'), () => clip(command('svg')))}
        {item(tr('menu.export_selection'), () => void exportSelection(), keysOf('ExportPng'), deskIcons.image)}
        {item(tr('menu.duplicate'), () => act('duplicate'), keysOf('Duplicate'), deskIcons.files)}
        {menu.turns && (
          <ContextMenuSub>
            <ContextMenuSubTrigger className="gap-x-1 pl-[4.75px]">
              <span className="size-[15px] flex-none" />
              {tr('menu.rotate')}</ContextMenuSubTrigger>
            <ContextMenuSubContent>
              {item(tr('menu.rotate_right'), () => command('rotateRight'), undefined, deskIcons.rotate)}
              {item(tr('menu.rotate_left'), () => command('rotateLeft'), undefined, deskIcons.rotate)}
              {item(tr('menu.rotate_half'), () => command('rotateHalf'), undefined, deskIcons.rotate)}
              {item(tr('menu.straighten'), () => command('straighten'), undefined, deskIcons.rotate)}
            </ContextMenuSubContent>
          </ContextMenuSub>
        )}
        <ContextMenuSeparator />
        {style(true)}
        {item(tr('menu.lock'), () => command('lock'), keysOf('LockSel'), deskIcons.lock)}
        {item(tr('menu.save_to_library'), saveToLibrary)}
        {!single && item(tr('menu.group'), () => command('group'), keysOf('GroupSel'))}
        {menu.groups && item(tr('menu.ungroup'), () => command('ungroup'), keysOf('UngroupSel'))}
        <ContextMenuSeparator />
        {!single && item(tr('menu.organize_these'), () => command('organize'))}
        {item(tr('menu.new_view'), () => command('newView'), undefined, deskIcons.plus)}
        <ContextMenuSeparator />
        {item(tr('menu.delete'), () => act('delete'), keysOf('DeleteSel'), deskIcons.trash, true)}
      </>
    );
  }

  /** The tools and the rail's other entries in their groups: rows with names in the wide rail, icons in the narrow
   * rail and on the floating bar, where the groups sit side by side. */
  function toolEntries(wide: boolean, bar: boolean) {
    const rule = bar ? <hr className="mx-1 h-5 w-px flex-none border-0 bg-border" /> : <hr className="my-1 h-px w-6 border-0 bg-border" />;
    const railTip = (label: string, keys: string, trigger: ReactNode) =>
      wide ? (
        trigger
      ) : (
        <Tooltip>
          <TooltipTrigger asChild>{trigger}</TooltipTrigger>
          <TooltipContent side={bar ? 'top' : 'right'}>
            {label}
            {keys && <span className="font-mono text-faint">{keys}</span>}
          </TooltipContent>
        </Tooltip>
      );
    return (
      <>
              {groups.map((tools, i) => (
                <div key={i} className={cn('flex gap-1', bar ? 'items-center' : 'flex-col', !wide && !bar && 'items-center')}>
                  {wide ? (
                    <span className={cn('px-2 pb-1 text-[11px] leading-[18px] font-semibold text-faint', i > 0 && 'pt-3')}>{tr(GROUP_HEADINGS[tools[0]?.group ?? 0] ?? '')}</span>
                  ) : (
                    i > 0 && rule
                  )}
                  {tools.map((tool) => (
                    <Tooltip key={tool.id}>
                      <TooltipTrigger asChild>
                        <button
                          aria-label={tool.label}
                          aria-pressed={overlay?.tool === tool.id}
                          className={cn(
                            'flex flex-none items-center rounded-md text-muted-foreground transition-colors duration-[120ms] hover:bg-accent hover:text-foreground aria-pressed:bg-[var(--selected)] aria-pressed:text-foreground',
                            wide ? 'h-8 w-full gap-1 px-2' : 'size-8 justify-center',
                          )}
                          onClick={() => pickTool(tool.id)}
                        >
                          <span className={cn('relative grid flex-none place-items-center', wide ? 'size-[15px]' : 'size-4')} aria-hidden="true">
                            <svg
                              viewBox="0 0 18 18"
                              className="flex-none overflow-visible fill-none stroke-current [stroke-linecap:round] [stroke-linejoin:round]"
                              style={railFit(wide ? tool.rowFit : tool.fit)}
                            >
                              {tool.marks.map((mark, j) => (
                                <path key={j} d={pathOf(mark)} className={cn('[stroke-width:1.5px] [vector-effect:non-scaling-stroke]', mark.fill && 'fill-current')} />
                              ))}
                            </svg>
                            {tool.cue && <span className="absolute inset-0 grid place-items-center font-mono text-[11px] leading-[14px]">{tool.cue}</span>}
                          </span>
                          {wide && (
                            <>
                              <span className="min-w-0 flex-1 truncate text-left text-[12.5px]">{tool.label}</span>
                              {tool.key && (
                                <span className="flex h-[18px] flex-none items-center rounded-[4px] border border-[var(--hairline)] px-1 text-[11px] leading-[14px] text-faint">{tool.key.toUpperCase()}</span>
                              )}
                            </>
                          )}
                        </button>
                      </TooltipTrigger>
                      {!wide && (
                        <TooltipContent side={bar ? 'top' : 'right'}>
                          {tool.label}
                          {tool.key && <span className="font-mono text-faint">{tool.key.toUpperCase()}</span>}
                        </TooltipContent>
                      )}
                    </Tooltip>
                  ))}
                </div>
              ))}
              {(
                [
                  [
                    'shell.tools_diagram',
                    <>
                      {extras.organize && railTip(tr('shell.organize'), keysOf('Organize'), <RailEntry label={tr('shell.organize')} icon={deskIcons.layoutDashboard} keys={keysOf('Organize')} wide={wide} onClick={() => command('organize')} />)}
                      <Popover open={st.appearance} onOpenChange={(open) => { st.appearance = open; render(); }}>
                        {railTip(tr('tools.appearance'), '', <PopoverTrigger asChild><RailEntry label={tr('tools.appearance')} icon={deskIcons.palette} wide={wide} pressed={st.appearance} /></PopoverTrigger>)}
                        <PopoverContent side="top" align="start" className="flex w-[280px] flex-wrap gap-2 p-2">
                          {extras.presets.map(([id, label]) => (
                            <button
                              key={id}
                              aria-label={label}
                              aria-pressed={id === extras.preset}
                              className="flex flex-col items-center gap-1 rounded-[7px] border border-[var(--hairline)] p-2 aria-pressed:border-foreground"
                              onClick={() => {
                                st.appearance = false;
                                command('preset', id);
                              }}
                            >
                              <span className="grid h-[34px] w-16 place-items-center">
                                <span className="h-[22px] w-[50px] rounded-[4px]" style={PRESET_SAMPLES[id]} />
                              </span>
                              <span className="text-[11.5px] leading-4 text-foreground">{label}</span>
                            </button>
                          ))}
                        </PopoverContent>
                      </Popover>
                    </>,
                  ],
                  [
                    'shell.tools_add',
                    <>
                      {rail.current.drawers.map((name) => (
                        <Fragment key={name}>
                          {railTip(tr(`side.${name}`), '', <RailEntry label={tr(`side.${name}`)} icon={name === 'icons' ? deskIcons.server : deskIcons.shapes} wide={wide} pressed={shownDrawer() === name} onClick={() => toggleDrawer(name)} />)}
                        </Fragment>
                      ))}
                      {railTip(tr('shell.add_picture'), '', <RailEntry label={tr('shell.add_picture')} icon={deskIcons.imagePlus} wide={wide} onClick={() => pictureInput.current?.click()} />)}
                      <input
                        ref={pictureInput}
                        type="file"
                        accept="image/*"
                        multiple
                        hidden
                        onChange={(event) => {
                          const files = Array.from(event.currentTarget.files ?? []);
                          event.currentTarget.value = '';
                          void insertPictures(files);
                        }}
                      />
                    </>,
                  ],
                ] as const
              ).map(([heading, entries]) => (
                <div key={heading} className={cn('flex gap-1', bar ? 'items-center' : 'flex-col', !wide && !bar && 'items-center')}>
                  {wide ? (
                    <span className="px-2 pt-3 pb-1 text-[11px] leading-[18px] font-semibold text-faint">{tr(heading)}</span>
                  ) : (
                    rule
                  )}
                  {entries}
                </div>
              ))}
      </>
    );
  }

  function projectPanel() {
    if (st.project === 'closed') return null;
    return (
      <ProjectPanel
        editor={editor}
        mode={st.project}
        width={st.projectWidth}
        left={railWidth()}
        changes={st.changes}
        onMode={setProject}
        onWidth={projectWidth}
        onItem={(id, kind) => void finishWriting().then(() => onItem?.(id, kind))}
        onChange={() => {
          rail.current.tools = [];
          refresh();
        }}
      />
    );
  }

  return (
    <TooltipProvider>
      <div
        className={cn(
          "grid h-full grid-rows-[44px_minmax(0,1fr)_28px] bg-[var(--chrome)] font-['Inter','Geist',system-ui,sans-serif] text-[13px] text-foreground select-none",
          st.prefs.motion === 'reduce' && '[&_*]:!animate-none [&_*]:!transition-none',
          st.prefs.motion === 'system' && 'motion-reduce:[&_*]:!animate-none motion-reduce:[&_*]:!transition-none',
        )}
      >
        <header className="flex min-w-0 items-center gap-3 border-b border-border px-3">
          {titleBar ? titleBar() : <>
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
          </>}
        </header>

        <div className="relative flex min-h-0 min-w-0">
          {!st.prefs.floatingTools && (
          <nav
            className={cn('flex flex-none flex-col border-r border-border py-2', st.wideRail ? 'w-[212px]' : 'w-12 items-center')}
            aria-label={tr('tools.label.select')}
          >
            <div className={cn('mb-2 flex w-full flex-none flex-col border-b border-border pb-2', st.wideRail ? 'px-2' : 'items-center')}>
              <RailButton label={tr('shell.project.title')} tip={tr('shell.project.tip')} icon={deskIcons.folder} wide={st.wideRail} pressed={st.project !== 'closed'} onClick={toggleProject} />
            </div>
            <div className={cn('flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto [scrollbar-width:none]', st.wideRail ? 'px-2' : 'items-center')}>
              {toolEntries(st.wideRail, false)}
            </div>
            <div className={cn('flex flex-none gap-1 pt-2', st.wideRail ? 'w-full items-center px-2' : 'flex-col items-center')}>
              {st.wideRail ? (
                <>
                  <RailButton label={tr('shell.tools_collapse')} icon={deskIcons.panelLeftClose} onClick={() => wideRail(false)} />
                  <span className="flex-1" />
                  <RailButton label={tr('shell.settings_tip')} icon={deskIcons.settings} onClick={() => onSettings?.()} />
                </>
              ) : (
                <>
                  <RailButton label={tr('shell.settings_tip')} icon={deskIcons.settings} onClick={() => onSettings?.()} />
                  <RailButton label={tr('shell.tools_expand')} icon={deskIcons.panelLeftOpen} onClick={() => wideRail(true)} />
                </>
              )}
            </div>
          </nav>
          )}
          {st.project === 'pinned' && projectPanel()}

          {shownDrawer() && (
            <Drawer
              name={shownDrawer() ?? 'library'}
              editor={editor}
              dark={dark}
              images={images.current}
              changes={st.changes}
              picked={(st.props?.count ?? 0) > 0}
              onClose={() => toggleDrawer(st.drawer ?? 'library', false)}
              onIcon={insertIcon}
              onCancelPick={() => {
                editor.cancel_pick_service();
                refresh();
              }}
              onInsert={insertFromLibrary}
              onSave={saveToLibrary}
              onImported={refresh}
            />
          )}

          <ContextMenu
            onOpenChange={(open) => {
              if (!open) return;
              void finishWriting();
              st.menu = JSON.parse(editor.menu());
              render();
            }}
          >
            <ContextMenuTrigger asChild>
              <div
                className="relative min-w-0 flex-1 overflow-hidden"
                ref={host}
                onContextMenu={(event) => {
                  st.menuAt = local(event);
                }}
              >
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
                  <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-3">
                    <p className="m-0 text-base font-medium text-foreground">{tr(`canvas.empty_title.${overlay.diagram}`)}</p>
                    {hints.length > 0 && (
                      <div className="flex gap-4">
                        {hints.map(([keys, label]) => (
                          <span key={label} className="flex items-center gap-1 text-[12.5px] font-medium text-muted-foreground">
                            {keys.split(' ').map((key) => (
                              <kbd key={key} className="grid h-5 min-w-5 place-items-center rounded-[4px] border border-[var(--hairline-strong)] bg-[var(--panel)] px-1 font-mono text-[11px] font-normal text-muted-foreground">
                                {key}
                              </kbd>
                            ))}
                            <span className="pl-0.5">{label}</span>
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                )}
                {overlay?.bar && !st.field && (
                  <FormatBar bar={overlay.bar} palettes={palettes} width={st.size.w} height={st.size.h} quick={st.quick} onSet={set} onService={pickService} />
                )}
                {lint.count > 0 && (
                  <button
                    className="absolute bottom-3 left-3 flex items-center gap-1.5 rounded-[var(--radius-row)] border border-[var(--hairline)] bg-[var(--panel)] px-2 py-1 text-[12.5px] transition-colors duration-[120ms] hover:bg-[var(--hover)]"
                    onClick={() => showPanel('check')}
                  >
                    <span className={cn('grid size-4 place-items-center rounded-full text-[11px] font-bold text-[var(--panel)]', lint.errors ? 'bg-[var(--danger)]' : 'bg-[var(--warning)]')}>!</span>
                    {tr('check.badge', { count: lint.count })}
                  </button>
                )}
                {st.find && <FindBar editor={editor} replacing={st.find.replacing} opened={st.find.opened} onChange={refresh} onClose={closeFind} />}
                {st.prefs.floatingTools && (
                  <div className="pointer-events-none absolute bottom-3 flex justify-center" style={{ left: clear, right: clear }}>
                    <div
                      role="toolbar"
                      aria-label={tr('tools.label.select')}
                      className="pointer-events-auto flex min-w-0 items-center gap-1 overflow-x-auto rounded-[12px] border border-[var(--hairline)] bg-[var(--raised)] p-1 shadow-[var(--float-shadow)] [scrollbar-width:none]"
                    >
                      <RailButton label={tr('shell.project.title')} tip={tr('shell.project.tip')} icon={deskIcons.folder} side="top" pressed={st.project !== 'closed'} onClick={toggleProject} />
                      <RailButton label={tr('shell.settings_tip')} icon={deskIcons.settings} side="top" onClick={() => onSettings?.()} />
                      <hr className="mx-1 h-5 w-px flex-none border-0 bg-border" />
                      {toolEntries(false, true)}
                    </div>
                  </div>
                )}
                {st.prefs.frameMeter && <FrameMeter right={minimapShown ? OVERLAY * 2 + MINIMAP_W : OVERLAY} />}
                {minimapShown && overlay?.minimap && <Minimap
                    map={overlay.minimap}
                    onCenter={(x, y) => (editor.center_on(x, y), refresh())}
                    onHide={() => {
                      saveSetting('hide_minimap', true);
                      st.prefs = storedPrefs();
                      editor.minimap_hidden();
                      refresh();
                    }}
                  />}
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
            <ContextMenuContent collisionPadding={8} onCloseAutoFocus={closeFocus}>{canvasMenu()}</ContextMenuContent>
          </ContextMenu>

          {shownPanel ? (
            <>
              <aside className="flex w-80 flex-none flex-col border-l border-border bg-[var(--panel)]" aria-label={tr(`side.${shownPanel}`)}>
                <div className="flex h-9 flex-none items-center justify-between border-b border-border pr-1.5 pl-3 text-[13px] font-medium">
                  {tr(`side.${shownPanel}`)}
                  <PanelButton label={tr('side.hide_panel')} icon={deskIcons.panelClose} onClick={() => showPanel(null)} />
                </div>
                <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto select-text [scrollbar-width:none]">{panelBody(shownPanel)}</div>
              </aside>
              <div className="flex w-10 flex-none flex-col items-center gap-1 border-l border-border bg-[var(--panel)] py-1">
                {panels.map((name) => (
                  <PanelButton key={name} label={tr(`side.${name}`)} icon={PANEL_ICONS[name] ?? deskIcons.sliders} pressed={shownPanel === name} onClick={() => showPanel(name)} />
                ))}
              </div>
            </>
          ) : (
            <div className="absolute top-0 right-0 grid h-9 w-12 place-items-center">
              <PanelButton label={tr('side.show_panel')} icon={deskIcons.panelOpen} onClick={() => showPanel(st.lastPanel)} />
            </div>
          )}
          {st.project === 'open' && projectPanel()}
          {editor.reviewing() && <Review editor={editor} dark={dark} images={images.current} onDone={refresh} />}
          {editor.comparing() && (
            <Compare
              editor={editor}
              dark={dark}
              images={images.current}
              onDone={refresh}
              onSave={(script) => download(`${st.overlay?.title || 'diagram'}.sql`, new Blob([script], { type: 'application/sql' }))}
            />
          )}
        </div>

        <footer className="flex min-w-0 items-center gap-4 border-t border-border px-3 text-[11.5px] text-muted-foreground">
          <span>{status?.kind}</span>
          {status?.selected && <span className="truncate">{status.selected}</span>}
          <span className="flex-1" />
          {status?.said && (
            <span role="status" className={cn('truncate', status.said.tone === 'error' && 'text-[var(--danger)]', status.said.tone === 'ok' && 'text-foreground')}>
              {status.said.text}
            </span>
          )}
          {st.backupAt !== null && overlay?.dirty && (
            <span>{backupAge < 60 ? tr('shell.backup_now') : tr('shell.backup_ago', { n: Math.floor(backupAge / 60) })}</span>
          )}
          <span>{status?.count}</span>
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                aria-pressed={overlay?.snap ?? true}
                className={cn(STATUS_BUTTON, overlay?.snap === false ? 'text-muted-foreground' : 'text-foreground')}
                onClick={() => {
                  editor.toggle_snap();
                  refresh();
                }}
              >
                <Icon svg={deskIcons.magnet} size={12} />
                {overlay?.snap === false ? tr('shell.snap_off') : tr('shell.snap_on')}
              </button>
            </TooltipTrigger>
            <TooltipContent side="top">{overlay?.snap === false ? tr('shell.snap_off_tip') : tr('shell.snap_on_tip')}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                className={cn(STATUS_BUTTON, 'font-mono text-foreground')}
                onClick={() => {
                  editor.fit();
                  refresh();
                }}
              >
                {Math.round((status?.zoom ?? 1) * 100)}%
              </button>
            </TooltipTrigger>
            <TooltipContent side="top">{tr('shell.fit_tip')}</TooltipContent>
          </Tooltip>
        </footer>
      </div>
    </TooltipProvider>
  );
}
