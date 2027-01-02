import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type ChangeEvent, type ClipboardEvent as ReactClipboardEvent, type FormEvent as ReactFormEvent, type KeyboardEvent as ReactKeyboardEvent, type MutableRefObject, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { ScrollArea } from '@/components/ui/scroll-area';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import { open, type Reader } from '../core';
import { tr } from '../i18n';
import * as homeIcons from '../home/icons';
import { shellIcons } from '../shell/icons';
import { barButton } from '../shell/TitleBar';
import { Presenting } from './Presenting';
import { deckState, type Deck, type DeckState } from '../slides/deck';
import { SlideEditor } from '../slides/SlideEditor';
import { Presenter, type PresenterSlide } from '../slides/Presenter';
import { PageMarks } from '../paper/PageMarks';
import { PaperToolbar, type ToolbarActions } from '../paper/PaperToolbar';
import { choicesOf, keyName, stateOf, type Boxed, type Covers, type Diagram, type Followed, type Writer, type WriterState } from '../paper/writer';
import { CoverLayer, type CoverEdit } from '../paper/CoverLayer';
import { PaperSide, type PaperPanel } from '../paper/PaperSide';
import { BrokenCard, LinkPicker, type Anchor } from '../paper/LinkLayers';
import { paperIcons } from '../paper/icons';

/** Screen pixels per Typst point at 100%: a point is 1/72 inch and a pixel 1/96 (paper.rs `ZOOM`). */
const PIXELS_PER_POINT = 96 / 72;
/** Gap between pages, and around them (paper.rs `PAGE_GAP`, space::SECTIONS). */
const PAGE_GAP = 24;
/** The zoom levels the status bar offers (paper.rs `ZOOM_LEVELS`). */
const ZOOM_LEVELS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2];
/** At this zoom and below the pages are laid out in rows, as thumbnails (paper.rs `GRID_ZOOM`). */
const GRID_ZOOM = 0.5;
const LEAST_ZOOM = 0.1;
const MOST_ZOOM = 4;
/** The room around the thumbnails (inset::PAGE) and between their rows (space::REGION). */
const GRID_INSET = 32;
const GRID_ROW_GAP = 48;
/** The status bar's buttons, as the Desk draws them. */
/** The filmstrip's thumbnails, the room around the slide on the stage and the height kept under it for the notes
 * (slides/filmstrip.rs `THUMB_W`, slides/stage.rs `STAGE_PAD`, `NOTES_H`). */
const THUMB_W = 148;
const STAGE_PAD = 28;
const NOTES_H = 156;
const STATUS_BUTTON = 'flex h-5 items-center gap-1 rounded-md px-1.5 transition-colors duration-[120ms] hover:bg-accent';

interface Page {
  svg: string;
  w: number;
  h: number;
  /** What the page shows, as the writer numbers it, so a page that did not change keeps its drawing. */
  key: string;
}

/** Space kept above and below the caret when the pages scroll to it (paper.rs `SCROLL_MARGIN`). */
const SCROLL_MARGIN = 80;
/** The most time between the presses of a double or triple click, in milliseconds. */
const MULTI_CLICK = 500;
/** How long a block a link led to stays marked, in milliseconds (links.rs `FLASH`). */
const FLASH = 1600;
/** Where the side panel's choice is kept: `properties`, `comments` or `none`. */
const PANEL = 'cardinal/paper-panel';

function storedPanel(): PaperPanel | null {
  const stored = localStorage.getItem(PANEL);
  return stored === 'properties' || stored === 'comments' ? stored : null;
}

/** The files a picker offers for a picture or a logo. */
const PICTURES = 'image/png,image/jpeg,image/gif,image/webp,image/svg+xml';

/** Lets a notice paint before work that holds the main thread. */
function nextPaint() {
  return new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
}

function today() {
  const date = new Date();
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()] as const;
}

/** How far down the pages `sheet` starts, in pixels from the top of what `desk` scrolls. */
function topOf(sheet: HTMLElement, desk: HTMLElement) {
  return sheet.getBoundingClientRect().top - desk.getBoundingClientRect().top + desk.scrollTop;
}

/** A page's drawing, set again only when its SVG changes, so the marks over it redraw alone. */
const PageArt = memo(function PageArt({ svg }: { svg: string }) {
  return <div className="absolute inset-0 [&>svg]:block [&>svg]:h-full [&>svg]:w-full" dangerouslySetInnerHTML={{ __html: svg }} />;
});

function percent(zoom: number) {
  return `${Math.round(zoom * 100)}%`;
}

/**
 * A document or a presentation in a tab. A document shows as the desktop's paper view (crates/cardinal/src/paper.rs):
 * its pages one under the other at their printed size, in rows of thumbnails when zoomed far out, the page, the words
 * and the zoom in the status bar. A presentation shows as its slides view (crates/cardinal/src/slides): the filmstrip,
 * the slide fitted on the stage and its notes. With a `writer`, a document is written on its pages as the desktop
 * writes on them (paper/text.rs): the toolbar over the pages, the caret, the selection and the keys.
 */
export function WideReader({
  reader,
  item,
  kind,
  title,
  dark,
  bar,
  toolbar,
  writer,
  onEdited,
  onOpenItem,
  link,
  deck,
}: {
  /** What lays the pages out: the reader, or the writer of a document being written. */
  reader: Reader | Writer;
  /** The id of the document or the presentation in the file. */
  item: string;
  kind: 'paper' | 'presentation';
  title: string;
  dark: boolean;
  /** The title bar, given the buttons this view puts after the command palette's. */
  bar: (actions: ReactNode) => ReactNode;
  /** The row of tools over the pages, once documents can be edited. */
  toolbar?: ReactNode;
  /** The document's writer, when it is written on rather than read. */
  writer?: Writer | null;
  /** Called after every change the writer makes, so the file can be kept. */
  onEdited?: () => void;
  /** Shows another document (`paper`) or a diagram (`model`) of the file in this tab. */
  onOpenItem?: (item: string, kind: 'paper' | 'model') => void;
  /** Filled with Ctrl+K's work in a document: choosing a link for the selected words, saying whether it did. */
  link?: MutableRefObject<(() => boolean) | null>;
  /** The presentation's editor, when its slides are edited rather than read. */
  deck?: Deck | null;
}) {
  const desk = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [stageSize, setStageSize] = useState({ w: 0, h: 0 });
  const [pages, setPages] = useState<Page[]>([]);
  const [failure, setFailure] = useState('');
  const [busy, setBusy] = useState(true);
  const [exporting, setExporting] = useState(false);
  /** What the last export says when it failed, in the status bar. */
  const [said, setSaid] = useState('');
  /** The slide the show started on, while it shows. */
  const [presenting, setPresenting] = useState<number | null>(null);
  /** What the show reads when the slides are edited: the file as it is now. */
  const [showReader, setShowReader] = useState<Reader | null>(null);
  /** The slide presenter mode started on, while it shows. */
  const [presenter, setPresenter] = useState<number | null>(null);
  const [decked, setDecked] = useState<DeckState | null>(null);
  const [deckScale, setDeckScale] = useState(0.5);
  const [zoom, setZoom] = useState(1);
  const [current, setCurrent] = useState(0);
  /** Where to scroll once the pages are drawn at a new zoom. */
  const scrollTo = useRef<{ left: number; top: number } | { page: number } | null>(null);
  const notes = useMemo(() => (kind === 'presentation' ? (JSON.parse((reader as Reader).notes(item)) as string[]) : []), [reader, item, kind]);
  const pagesNow = useRef(pages);
  pagesNow.current = pages;
  /** What the writer draws over the pages and in the toolbar. */
  const [written, setWritten] = useState<WriterState | null>(null);
  const choices = useMemo(() => (writer ? choicesOf(writer) : null), [writer]);
  /** The box that takes the keys and the text typed, kept at the caret for the input method's window. */
  const input = useRef<HTMLTextAreaElement>(null);
  const [focused, setFocused] = useState(false);
  /** Whether the next drawing brings the caret into view. */
  const reveal = useRef(false);
  /** Whether the paste under way is Ctrl+Shift+V's, which keeps only the text. */
  const plain = useRef(false);
  const composing = useRef(false);
  const pressed = useRef(false);
  const [width, setWidth] = useState(() => window.innerWidth);
  const [covers, setCovers] = useState<Covers | null>(null);
  const [coverEdit, setCoverEdit] = useState<CoverEdit | null>(null);
  const [hovered, setHovered] = useState<number | null>(null);
  const [panel, setPanel] = useState<PaperPanel | null>(storedPanel);
  /** Counts the writer's changes, so the side panel reads it again. */
  const [changes, setChanges] = useState(0);
  const [linking, setLinking] = useState<Anchor | null>(null);
  const [broken, setBroken] = useState<{ target: string; at: Anchor } | null>(null);
  /** The block a followed link marked, while it shows. */
  const [flash, setFlash] = useState<Boxed | null>(null);
  const flashTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  /** Whether the next drawing scrolls the marked block into view. */
  const toFlash = useRef(false);
  /** The picture file input, and what the file picked goes to. */
  const pictures = useRef<HTMLInputElement>(null);
  const pictureFor = useRef<'picture' | 'logo'>('picture');
  /** The side handle being dragged: the middle of the diagram and the text column's width, in client pixels. */
  const handle = useRef<{ middle: number; column: number } | null>(null);
  const lastPress = useRef<{ at: number; x: number; y: number; count: number } | null>(null);
  const zoomNow = useRef(zoom);
  zoomNow.current = zoom;
  const slides = kind === 'presentation';
  const grid = zoom <= GRID_ZOOM;
  const scale = PIXELS_PER_POINT * zoom;

  useEffect(() => {
    let live = true;
    (async () => {
      setBusy(true);
      setFailure('');
      await nextPaint();
      if (!live) return;
      try {
        // A deck's slides keep their aesthetic's paper in the dark theme too, as the desktop's slide view draws them.
        const count = deck ? deck.lay_out(false) : slides ? (reader as Reader).present(item, dark, ...today()) : reader.lay_out(item, dark, ...today());
        const next = drawn(count);
        setPages(next);
        if (deck) setDecked(deckState(deck));
        if (writer) {
          setWritten(stateOf(writer));
          setCovers(JSON.parse(writer.covers()));
        }
        setCurrent((page) => Math.min(page, Math.max(next.length - 1, 0)));
      } catch (error) {
        setFailure(tr('paper.layout_failed', { error: error instanceof Error ? error.message : String(error) }));
      } finally {
        setBusy(false);
      }
    })();
    return () => {
      live = false;
    };
  }, [reader, item, dark, slides, writer, deck]);

  /** The `count` pages laid out last, keeping the drawing of each the writer says did not change. */
  function drawn(count: number): Page[] {
    const next: Page[] = [];
    for (let i = 0; i < count; i++) {
      const key = writer ? writer.page_key(i) : '';
      const kept = pagesNow.current[i];
      if (writer && kept && kept.key === key) {
        next.push(kept);
        continue;
      }
      const source = deck ?? reader;
      const [w, h] = source.page_size(i);
      next.push({ svg: source.page(i) ?? '', w: w ?? 595, h: h ?? 842, key });
    }
    return next;
  }

  /** Lays the pages out again after the writer changed them, and draws what it says; with `show`, scrolls to the
   * caret. */
  function refresh(show = true) {
    if (!writer) return;
    try {
      const next = drawn(writer.lay_out(item, dark, ...today()));
      pagesNow.current = next;
      setPages(next);
      setFailure('');
    } catch (error) {
      setFailure(tr('paper.layout_failed', { error: error instanceof Error ? error.message : String(error) }));
    }
    setWritten(stateOf(writer));
    setCovers(JSON.parse(writer.covers()));
    setChanges((n) => n + 1);
    reveal.current = show;
    const marked: Boxed | null = JSON.parse(writer.take_flash());
    if (marked) {
      setFlash(marked);
      toFlash.current = true;
      reveal.current = false;
      if (flashTimer.current) clearTimeout(flashTimer.current);
      flashTimer.current = setTimeout(() => setFlash(null), FLASH);
    }
    onEdited?.();
  }

  /** How many presses `event` makes in a row: a pointer press's `detail` stays 0, so the run is counted here. */
  function clicksOf(event: ReactPointerEvent) {
    const last = lastPress.current;
    const again = last && event.timeStamp - last.at < MULTI_CLICK && Math.hypot(event.clientX - last.x, event.clientY - last.y) < 4;
    const count = again ? (last.count % 3) + 1 : 1;
    lastPress.current = { at: event.timeStamp, x: event.clientX, y: event.clientY, count };
    return Math.max(event.detail, count);
  }

  /** Reads the deck again after a change, laying the slides out anew with `laidOut`. */
  function refreshDeck(laidOut: boolean) {
    if (!deck) return;
    if (laidOut) {
      try {
        const next = drawn(deck.lay_out(false));
        pagesNow.current = next;
        setPages(next);
        setFailure('');
      } catch (error) {
        setFailure(tr('paper.layout_failed', { error: error instanceof Error ? error.message : String(error) }));
      }
    }
    const state = deckState(deck);
    setDecked(state);
    if (state) setCurrent(state.selected);
    onEdited?.();
  }

  /** What the show and the PDF read: the reader, or the file as the deck has it now. */
  function readerNow(): Reader {
    if (!deck) return reader as Reader;
    deck.commit();
    return open(deck.save());
  }

  /** Follows the link under client point (`x`, `y`) of page `page`; `false` when there is none. */
  function follow(page: number, x: number, y: number, clientX: number, clientY: number): boolean {
    if (!writer) return false;
    const followed: Followed | null = JSON.parse(writer.follow_at(page, x, y));
    if (!followed) return false;
    if (followed.to === 'block') refresh(false);
    else if (followed.to === 'document') onOpenItem?.(followed.id, 'paper');
    else setBroken({ target: followed.target, at: { x: clientX, y: clientY + 28 } });
    return true;
  }

  /** Opens the choice of a link's target for the selected words, or for the broken link last followed. */
  function startLink(fromBroken: boolean) {
    if (!writer) return false;
    if (writer.start_link(fromBroken) === undefined) return false;
    const caret = written?.selection[written.selection.length - 1] ?? written?.caret;
    const sheet = caret ? desk.current?.querySelector<HTMLElement>(`[data-page="${caret.page}"]`) : null;
    const rect = sheet?.getBoundingClientRect();
    setLinking(caret && rect ? { x: rect.left + caret.x * scale, y: rect.top + (caret.y + caret.h) * scale + 6 } : { x: window.innerWidth / 2 - 210, y: 120 });
    return true;
  }

  /** Page Up or Page Down: scrolls a screen and puts the caret where the view put the point it was at. */
  function pageKey(direction: 1 | -1, extend: boolean) {
    const target = desk.current;
    const caret = written?.caret;
    if (!target || !writer) return;
    const step = direction * target.clientHeight;
    const before = target.scrollTop;
    target.scrollTo(target.scrollLeft, before + step);
    const sheet = caret ? target.querySelector<HTMLElement>(`[data-page="${caret.page}"]`) : null;
    if (!caret || !sheet) return;
    const rect = sheet.getBoundingClientRect();
    const moved = target.scrollTop - before;
    const at = pagePoint(rect.left + caret.x * scale, rect.top + (caret.y + caret.h / 2) * scale + step - moved);
    if (!at) return;
    writer.page_to(...at, extend);
    refresh(false);
  }

  /** Starts dragging a side handle of the selected diagram. */
  function pressHandle(event: ReactPointerEvent) {
    const block = written?.block;
    const sheet = block ? desk.current?.querySelector<HTMLElement>(`[data-page="${block.page}"]`) : null;
    if (!block || !sheet || !written?.diagram) return;
    // The ring, and so the handles, span the text column whatever the diagram's width.
    const rect = sheet.getBoundingClientRect();
    handle.current = { middle: rect.left + (block.x + block.w / 2) * scale, column: block.w * scale };
    event.currentTarget.setPointerCapture?.(event.pointerId);
  }

  /** Asks for a picture file, for the paper or for the cover's logo. */
  function pickPicture(forWhat: 'picture' | 'logo') {
    pictureFor.current = forWhat;
    pictures.current?.click();
  }

  async function picturePicked(event: ChangeEvent<HTMLInputElement>) {
    const box = event.currentTarget;
    const file = box.files?.[0];
    box.value = '';
    if (!file || !writer) return;
    const bytes = new Uint8Array(await file.arrayBuffer());
    const done = pictureFor.current === 'logo' ? writer.set_logo(file.name, bytes) : writer.insert_picture(file.name, bytes);
    if (!done) {
      setSaid(tr('workspace.picture_unreadable'));
      return;
    }
    setSaid('');
    refresh();
    write();
  }

  function showPanel(next: PaperPanel | null) {
    setPanel(next);
    localStorage.setItem(PANEL, next ?? 'none');
  }

  /** Gives the keys back to the page, as after a toolbar button or menu. */
  function write() {
    input.current?.focus({ preventScroll: true });
  }

  /** Runs `change` on the writer, lays the pages out and goes on writing. */
  function act(change: (writer: Writer) => void) {
    if (!writer) return;
    change(writer);
    refresh();
    write();
  }

  if (link && writer && !slides) link.current = () => !linking && (written?.selection.length ?? 0) > 0 && startLink(false);

  const toolbarActions: ToolbarActions = {
    style: (index) => act((w) => w.set_style(index)),
    flag: (flag, on) => act((w) => w.set_flag(flag, on)),
    color: (index) => act((w) => w.set_color(index)),
    highlight: (index) => act((w) => w.set_highlight(index)),
    align: (index) => act((w) => w.set_align(index)),
    list: (ordered) => act((w) => w.toggle_list(ordered)),
    insert: (group, index) => {
      if (!writer) return '';
      const asked = writer.insert(group, index);
      refresh();
      if (!asked) write();
      return asked;
    },
    diagram: (id) => act((w) => w.insert_diagram(id)),
    preview: (id) => (writer ? JSON.parse(writer.preview(id)) : null),
    picture: () => pickPicture('picture'),
    write,
  };

  function diagrams(): Diagram[] {
    return writer ? JSON.parse(writer.diagrams()) : [];
  }

  /** The page under client point (`x`, `y`), or the nearest one, and the point on it in points. */
  function pagePoint(x: number, y: number): [number, number, number] | null {
    const sheets = desk.current?.querySelectorAll<HTMLElement>('[data-page]');
    let best: [number, number, number] | null = null;
    let distance = Infinity;
    sheets?.forEach((sheet) => {
      const box = sheet.getBoundingClientRect();
      const away = Math.max(box.top - y, y - box.bottom, 0);
      if (away < distance) {
        distance = away;
        best = [Number(sheet.dataset.page), (x - box.left) / scale, (y - box.top) / scale];
      }
    });
    return best;
  }

  useEffect(() => {
    if (!writer) return;
    const moved = (event: PointerEvent) => {
      const dragged = handle.current;
      if (dragged) {
        if (writer.drag_width((2 * Math.abs(event.clientX - dragged.middle)) / dragged.column)) refresh(false);
        return;
      }
      if (!pressed.current) return;
      const at = pagePoint(event.clientX, event.clientY);
      if (!at) return;
      writer.drag_to(...at);
      setWritten(stateOf(writer));
    };
    const up = () => {
      handle.current = null;
      if (!pressed.current) return;
      pressed.current = false;
      writer.release();
    };
    const resized = () => setWidth(window.innerWidth);
    window.addEventListener('pointermove', moved);
    window.addEventListener('pointerup', up);
    window.addEventListener('resize', resized);
    return () => {
      window.removeEventListener('pointermove', moved);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('resize', resized);
    };
  });

  useLayoutEffect(() => {
    // The box that takes the typing stands at the caret, where the input method opens its window.
    const caret = written?.caret;
    const box = input.current;
    const sheet = caret ? desk.current?.querySelector<HTMLElement>(`[data-page="${caret.page}"]`) : null;
    if (box && caret && sheet) {
      const rect = sheet.getBoundingClientRect();
      box.style.left = `${rect.left + caret.x * scale}px`;
      box.style.top = `${rect.top + caret.y * scale}px`;
      box.style.height = `${caret.h * scale}px`;
    }
    const target = desk.current;
    const marked = flash ? target?.querySelector<HTMLElement>(`[data-page="${flash.page}"]`) : null;
    if (toFlash.current && flash && marked && target) {
      toFlash.current = false;
      const middle = topOf(marked, target) + (flash.y + flash.h / 2) * scale;
      target.scrollTo(target.scrollLeft, Math.max(middle - target.clientHeight / 2, 0));
    }
    if (!reveal.current || !caret || !sheet || !target) return;
    reveal.current = false;
    const top = topOf(sheet, target) + caret.y * scale;
    const bottom = top + caret.h * scale;
    const view = target.clientHeight;
    const margin = Math.min(SCROLL_MARGIN, view / 4);
    if (top < target.scrollTop + margin) target.scrollTo(target.scrollLeft, Math.max(top - margin, 0));
    else if (bottom > target.scrollTop + view - margin) target.scrollTo(target.scrollLeft, bottom - view + margin);
  });

  function keyDown(event: ReactKeyboardEvent<HTMLTextAreaElement>) {
    if (!writer || composing.current || event.nativeEvent.isComposing) return;
    const native = event.nativeEvent;
    const name = keyName(native);
    if (!name) return;
    const ctrl = native.ctrlKey || native.metaKey;
    if (ctrl && name === 'v') {
      plain.current = native.shiftKey;
      return;
    }
    if (!ctrl && (name === 'pageup' || name === 'pagedown')) {
      event.preventDefault();
      pageKey(name === 'pagedown' ? 1 : -1, native.shiftKey);
      return;
    }
    if (writer.key(name, ctrl, native.shiftKey, native.altKey)) {
      event.preventDefault();
      event.stopPropagation();
      refresh();
    } else if (name === 'tab') event.preventDefault();
  }

  function typed(event: ReactFormEvent<HTMLTextAreaElement>) {
    const box = event.currentTarget;
    if (!writer || composing.current || !box.value) return;
    writer.type_text(box.value);
    box.value = '';
    refresh();
  }

  function copied(event: ReactClipboardEvent<HTMLTextAreaElement>, cut: boolean) {
    if (!writer) return;
    const copy: { text: string; html: string } | null = JSON.parse(writer.copy(cut));
    event.preventDefault();
    if (!copy) return;
    event.clipboardData.setData('text/plain', copy.text);
    event.clipboardData.setData('text/html', copy.html);
    if (cut) refresh();
  }

  function pasted(event: ReactClipboardEvent<HTMLTextAreaElement>) {
    if (!writer) return;
    event.preventDefault();
    writer.paste(event.clipboardData.getData('text/plain'), event.clipboardData.getData('text/html'), plain.current);
    plain.current = false;
    refresh();
  }

  useEffect(() => {
    const target = stage.current;
    if (!target) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setStageSize({ w: entry.contentRect.width, h: entry.contentRect.height });
    });
    observer.observe(target);
    return () => observer.disconnect();
  }, [slides]);

  useLayoutEffect(() => {
    const target = desk.current;
    const wanted = scrollTo.current;
    if (!target || !wanted) return;
    scrollTo.current = null;
    if ('page' in wanted) {
      const sheet = target.querySelector<HTMLElement>(`[data-page="${wanted.page}"]`);
      if (sheet) target.scrollTo(target.scrollLeft, topOf(sheet, target) - PAGE_GAP);
    } else target.scrollTo(Math.max(wanted.left, 0), Math.max(wanted.top, 0));
  });

  /** Sets the zoom to `next`, keeping what is under `x`, `y` (pixels from the desk's corner) there. */
  function zoomAt(next: number, x: number, y: number) {
    const target = desk.current;
    if (!target) return;
    const clamped = Math.min(Math.max(next, LEAST_ZOOM), MOST_ZOOM);
    if (clamped <= GRID_ZOOM !== zoomNow.current <= GRID_ZOOM) scrollTo.current = { page: current };
    else {
      const factor = clamped / zoomNow.current;
      scrollTo.current = { left: (target.scrollLeft + x) * factor - x, top: (target.scrollTop + y) * factor - y };
    }
    zoomNow.current = clamped;
    setZoom(clamped);
  }

  /** Sets the zoom keeping the current page in view, as the status bar's menu does. */
  function zoomTo(next: number) {
    const target = desk.current;
    zoomAt(next, (target?.clientWidth ?? 0) / 2, 0);
    if (next > GRID_ZOOM && zoomNow.current > GRID_ZOOM) scrollTo.current = { page: current };
  }

  function step(direction: 1 | -1) {
    const levels = direction > 0 ? ZOOM_LEVELS : [...ZOOM_LEVELS].reverse();
    const next = levels.find((level) => (direction > 0 ? level > zoomNow.current + 0.001 : level < zoomNow.current - 0.001));
    if (next !== undefined) zoomTo(next);
  }

  useEffect(() => {
    const target = desk.current;
    if (!target) return;
    // Ctrl and the wheel (or a trackpad pinch) zoom around the pointer instead of zooming the whole page.
    const wheel = (event: WheelEvent) => {
      if ((!event.ctrlKey && !event.metaKey) || slides) return;
      event.preventDefault();
      const box = target.getBoundingClientRect();
      zoomAt(zoomNow.current * Math.exp(-event.deltaY / 300), event.clientX - box.left, event.clientY - box.top);
    };
    target.addEventListener('wheel', wheel, { passive: false });
    target.addEventListener('scroll', scrolled);
    return () => {
      target.removeEventListener('wheel', wheel);
      target.removeEventListener('scroll', scrolled);
    };
  });

  useEffect(() => {
    const keys = (event: KeyboardEvent) => {
      if (presenting !== null || event.altKey) return;
      const typing = event.target instanceof HTMLElement && event.target.closest('input, textarea, [contenteditable]');
      if (presenter !== null) return;
      if (slides && !typing && !event.ctrlKey && !event.metaKey) {
        // The filmstrip's keys: the arrows and the page keys pick the slide before or after.
        const by = ['ArrowDown', 'ArrowRight', 'PageDown'].includes(event.key) ? 1 : ['ArrowUp', 'ArrowLeft', 'PageUp'].includes(event.key) ? -1 : 0;
        if (!by) return;
        event.preventDefault();
        if (deck) {
          deck.select(Math.max(current + by, 0));
          refreshDeck(false);
        } else setCurrent((page) => Math.min(Math.max(page + by, 0), Math.max(pages.length - 1, 0)));
        return;
      }
      if (deck && !typing && (event.ctrlKey || event.metaKey) && ['z', 'y'].includes(event.key.toLowerCase())) {
        event.preventDefault();
        const again = event.key.toLowerCase() === 'y' || event.shiftKey;
        if (again ? deck.redo() : deck.undo()) refreshDeck(true);
        return;
      }
      if (!(event.ctrlKey || event.metaKey) || slides) return;
      if (event.key === '=' || event.key === '+') step(1);
      else if (event.key === '-') step(-1);
      else if (event.key === '0') zoomTo(1);
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  });

  function scrolled() {
    const target = desk.current;
    if (!target) return;
    const middle = target.scrollTop + target.clientHeight / 2;
    const sheets = target.querySelectorAll<HTMLElement>('[data-page]');
    let page = 0;
    sheets.forEach((sheet, i) => {
      if (topOf(sheet, target) <= middle) page = i;
    });
    setCurrent(page);
  }

  useEffect(() => {
    // Escape leaves the whole screen before the show hears it; leaving the whole screen ends the show.
    const left = () => {
      if (!document.fullscreenElement) setPresenting(null);
    };
    document.addEventListener('fullscreenchange', left);
    return () => document.removeEventListener('fullscreenchange', left);
  }, []);

  /** Shows the slides over the whole screen from slide `from`, as the desktop's show does. */
  function present(from: number) {
    if (deck) setShowReader(readerNow());
    setPresenting(from);
    // The show still runs in the window when the browser refuses the whole screen.
    document.documentElement.requestFullscreen?.().catch(() => undefined);
  }

  function stopPresenting() {
    setPresenting(null);
    if (document.fullscreenElement) document.exitFullscreen().catch(() => undefined);
  }

  /** Downloads `bytes` as `name`. */
  function download(bytes: Uint8Array, name: string, type: string) {
    const url = URL.createObjectURL(new File([new Uint8Array(bytes)], name, { type }));
    const link = document.createElement('a');
    link.href = url;
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
  }

  /** Writes the document as a PDF, as it prints, or in another format (`md`, `html`), and downloads it. */
  async function exportAs(format: 'pdf' | 'md' | 'html') {
    setExporting(true);
    setSaid('');
    await nextPaint();
    try {
      if (format === 'pdf') download(slides ? readerNow().slides_pdf(item, ...today()) : reader.pdf(item, ...today()), `${title}.pdf`, 'application/pdf');
      else download(reader.export_paper(item, format), `${title}.${format}`, format === 'md' ? 'text/markdown' : 'text/html');
    } catch (error) {
      console.error(error);
      setSaid(format === 'pdf' ? tr('paper.pdf.failed') : tr('workspace.export_failed', { error: error instanceof Error ? error.message : String(error) }));
    } finally {
      setExporting(false);
    }
  }

  const waiting = busy || exporting || !pages.length;
  /** Whether the side panel shows beside the pages. */
  const side = !!writer && !slides && panel !== null;
  const formats: ['pdf' | 'md' | 'html', string][] = slides
    ? [['pdf', tr('paper.export.pdf')]]
    : [
        ['pdf', tr('paper.export.pdf')],
        ['html', tr('paper.export.html')],
        ['md', tr('paper.export.markdown')],
      ];
  const actions = (
    <>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <button className={barButton(false)} disabled={waiting}>
            {tr('paper.export.label')}
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent desk align="end" sideOffset={2}>
          {formats.map(([format, label]) => (
            <DropdownMenuItem desk key={format} onSelect={() => void exportAs(format)}>
              {label}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      {slides ? (
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <button className={cn(barButton(true), 'gap-1')} disabled={waiting}>
              <Icon svg={homeIcons.play} size={14} />
              {tr('slides.present.label')}
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent desk align="end" sideOffset={2}>
            <DropdownMenuItem desk onSelect={() => present(0)}>{tr('slides.present.start')}</DropdownMenuItem>
            <DropdownMenuItem desk onSelect={() => present(current)}>{tr('slides.present.here')}</DropdownMenuItem>
            {deck && (
              <DropdownMenuItem desk onSelect={() => setPresenter(current)}>
                {tr('slides.present.presenter')}
              </DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      ) : (
        <button className={barButton(true)} disabled={waiting} onClick={() => void exportAs('pdf')}>
          {tr('paper.export.generate_pdf')}
        </button>
      )}
    </>
  );

  const pins: [number, number, number, number][] = useMemo(() => (writer ? JSON.parse(writer.pins()) : []), [writer, changes]);
  const sheets = pages.map((page, i) => {
    const sheet = writer && !grid && written ? (
      <div
        key={i}
        data-page={i}
        className="relative flex-none cursor-text shadow-[0_0_0_0.67px_var(--hairline-strong)] select-none"
        style={{ width: page.w * scale, height: page.h * scale }}
        onPointerEnter={() => setHovered(i)}
        onPointerLeave={() => setHovered((was) => (was === i ? null : was))}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.preventDefault();
          const box = event.currentTarget.getBoundingClientRect();
          const x = (event.clientX - box.left) / scale;
          const y = (event.clientY - box.top) / scale;
          if ((event.ctrlKey || event.metaKey) && follow(i, x, y, event.clientX, event.clientY)) return;
          writer.press(i, x, y, clicksOf(event), event.shiftKey);
          pressed.current = true;
          write();
          refresh(false);
        }}
      >
        <PageArt svg={page.svg} />
        {flash?.page === i && (
          <span
            aria-hidden
            className="pointer-events-none absolute rounded-[4px] border-2 border-[var(--danger)] bg-[color-mix(in_srgb,var(--danger)_12%,transparent)]"
            style={{ left: flash.x * scale - 8, top: flash.y * scale - 8, width: flash.w * scale + 16, height: flash.h * scale + 16 }}
          />
        )}
        <PageMarks page={i} scale={scale} state={written} focused={focused} onSlash={(index) => act((w) => w.pick_slash(index))} onHandle={pressHandle} />
        {covers && (
          <CoverLayer
            page={i}
            pageW={page.w}
            scale={scale}
            covers={covers}
            hovered={hovered === i}
            editing={coverEdit}
            valueOf={(key) => writer.cover_value(key)}
            onEdit={setCoverEdit}
            onDone={(key, typed) => {
              if (writer.set_cover(key, typed)) refresh(false);
              write();
            }}
            onStatus={(index) => {
              if (writer.set_prop('status', String(index))) refresh(false);
              write();
            }}
          />
        )}
        {pins
          .filter(([, pinPage]) => pinPage === i)
          .map(([n, , y]) => (
            <button
              key={n}
              aria-label={tr('side.comments')}
              className="absolute flex size-5 items-center justify-center rounded-full bg-[var(--text)] font-mono text-[11px] leading-[14px] text-[var(--on-primary)]"
              style={{ left: page.w * scale + 14 * scale, top: y * scale }}
              onPointerDown={(event) => event.stopPropagation()}
              onClick={() => showPanel('comments')}
            >
              {n}
            </button>
          ))}
      </div>
    ) : (
      <div
        key={i}
        data-page={i}
        className="relative flex-none shadow-[0_0_0_0.67px_var(--hairline-strong)] [&>svg]:block [&>svg]:h-full [&>svg]:w-full"
        style={{ width: page.w * scale, height: page.h * scale }}
        dangerouslySetInnerHTML={{ __html: page.svg }}
      />
    );
    if (!grid) return sheet;
    return (
      <button
        key={i}
        className="flex flex-col items-center gap-2 outline-none"
        onClick={() => {
          setCurrent(i);
          scrollTo.current = { page: i };
          zoomNow.current = 1;
          setZoom(1);
        }}
      >
        <span className={cn('relative block', i === current && 'outline-2 outline-offset-2 outline-[var(--accent)] rounded-[1px]')}>{sheet}</span>
        <span className={cn('text-[11.5px] leading-4', i === current ? 'text-foreground' : 'text-muted-foreground')}>{i + 1}</span>
      </button>
    );
  });

  const shown = slides ? pages[current] : undefined;
  // The slide fills the stage but for its margin and the notes under it (slides/stage.rs `stage_scale`).
  const slideW = (shown?.w ?? 0) * PIXELS_PER_POINT;
  const slideH = (shown?.h ?? 0) * PIXELS_PER_POINT;
  const stageScale =
    shown && stageSize.w > 0 ? Math.min(Math.max(Math.min((stageSize.w - 2 * STAGE_PAD) / slideW, (stageSize.h - 2 * STAGE_PAD - NOTES_H) / slideH), 0.1), 2) : 0.5;
  const outline: [string, { title: string; notes: string; seconds: number }[]] | null = useMemo(() => (deck && decked ? JSON.parse(deck.outline()) : null), [deck, decked]);
  const readMinutes = useMemo(() => (slides && !deck ? (reader as Reader).minutes(item) : 0), [reader, item, slides, deck]);
  const minutes = outline ? Math.ceil(outline[1].reduce((sum, slide) => sum + slide.seconds, 0) / 60) : readMinutes;
  const readWords = useMemo(() => (slides ? 0 : reader.words(item)), [reader, item, slides]);
  const words = written ? written.words : readWords;
  return (
    <div className="grid h-full grid-cols-[minmax(0,1fr)_auto] grid-rows-[44px_auto_minmax(0,1fr)_28px] bg-[var(--chrome)] text-[13px] text-foreground">
      <header className="col-span-2 col-start-1 row-start-1 flex min-w-0 items-center border-b border-border bg-[var(--chrome)] px-3">{bar(actions)}</header>
      <div className={cn('col-start-1 row-start-2 min-w-0', !side && 'col-span-2')}>
        {writer && written && choices ? (
          <PaperToolbar state={written} choices={choices} width={width} diagrams={diagrams} actions={toolbarActions} sideShown={side} onShowSide={() => showPanel('properties')} />
        ) : (
          toolbar
        )}
        {writer && (
          <textarea
            ref={input}
            aria-label={title}
            autoCapitalize="off"
            autoComplete="off"
            spellCheck={false}
            className="pointer-events-none fixed top-0 left-0 z-[-1] w-px resize-none overflow-hidden border-0 bg-transparent p-0 text-transparent opacity-0 outline-none"
            onKeyDown={keyDown}
            onInput={typed}
            onCompositionStart={() => (composing.current = true)}
            onCompositionUpdate={(event) => {
              if (!writer) return;
              writer.compose(event.data, false);
              refresh();
            }}
            onCompositionEnd={(event) => {
              composing.current = false;
              event.currentTarget.value = '';
              if (!writer) return;
              writer.compose(event.data ?? '', true);
              refresh();
            }}
            onCopy={(event) => copied(event, false)}
            onCut={(event) => copied(event, true)}
            onPaste={pasted}
            onFocus={() => setFocused(true)}
            onBlur={() => setFocused(false)}
          />
        )}
      </div>
      {side && writer && panel && (
        <div className="col-start-2 row-span-2 row-start-2 flex min-h-0">
          <PaperSide
            writer={writer}
            dark={dark}
            shown={panel}
            changes={changes}
            onShow={showPanel}
            onChange={() => refresh(false)}
            onLogo={() => pickPicture('logo')}
            onOpen={(model) => onOpenItem?.(model, 'model')}
            onCopyDdl={() => {
              const ddl = writer.block_ddl();
              if (ddl) void navigator.clipboard?.writeText(ddl).catch((error: unknown) => setSaid(String(error)));
            }}
          />
        </div>
      )}
      {slides && deck && decked ? (
        <SlideEditor deck={deck} state={decked} failure={failure} onChange={refreshDeck} onSay={setSaid} onScale={setDeckScale} />
      ) : slides ? (
        <div className="col-span-2 row-start-3 grid min-h-0 grid-cols-[196px_minmax(0,1fr)]">
          <aside className="flex min-h-0 flex-col border-r border-[var(--hairline)] bg-panel">
            <div className="flex h-10 flex-none items-center gap-2 px-3">
              <span className="text-[12.5px] leading-4 font-semibold">{tr('slides.slides')}</span>
              <span className="font-mono text-[11.5px] leading-4 text-muted-foreground">{pages.length}</span>
            </div>
            <ScrollArea className="min-h-0 flex-1">
              <div className="flex flex-col gap-2 px-2 pb-3" role="listbox" aria-label={tr('slides.slides')}>
                {pages.map((page, i) => (
                  <button
                    key={i}
                    role="option"
                    aria-selected={i === current}
                    className="group flex items-start gap-2 py-1 text-left outline-none"
                    onClick={() => setCurrent(i)}
                  >
                    <span className={cn('w-3.5 flex-none text-right font-mono text-[11px] leading-[14px]', i === current ? 'text-foreground' : 'text-muted-foreground')}>{i + 1}</span>
                    <span
                      className={cn(
                        'block flex-none overflow-hidden rounded-[4px] transition-shadow duration-[120ms] [&>svg]:block [&>svg]:h-full [&>svg]:w-full',
                        i === current ? 'shadow-[0_0_0_2px_var(--text)]' : 'shadow-[0_0_0_1px_var(--hairline)] group-hover:shadow-[0_0_0_1px_var(--text-faint)]',
                      )}
                      style={{ width: THUMB_W, height: (page.h * THUMB_W) / page.w }}
                      dangerouslySetInnerHTML={{ __html: page.svg }}
                    />
                  </button>
                ))}
              </div>
            </ScrollArea>
          </aside>
          <div ref={stage} className="relative min-h-0 overflow-hidden bg-recessed">
            {shown && (
              <div className="flex size-full flex-col items-center gap-4" style={{ padding: STAGE_PAD }}>
                <div
                  className="flex-none shadow-[0_0_0_1px_var(--hairline)] [&>svg]:block [&>svg]:h-full [&>svg]:w-full"
                  style={{ width: slideW * stageScale, height: slideH * stageScale }}
                  dangerouslySetInnerHTML={{ __html: shown.svg }}
                />
                <div className="flex flex-col gap-2" style={{ width: slideW * stageScale }}>
                  <span className="text-[12.5px] leading-4 text-muted-foreground">{tr('slides.notes_of', { n: current + 1 })}</span>
                  <p
                    aria-label={tr('slides.notes')}
                    className="m-0 min-h-[88px] rounded-[7px] border border-[var(--hairline)] bg-panel p-3 text-[13px] leading-5 whitespace-pre-wrap"
                  >
                    {notes[current] ?? ''}
                  </p>
                </div>
              </div>
            )}
            {failure && (
              <p role="alert" className="absolute inset-0 m-0 grid place-items-center text-muted-foreground">
                {failure}
              </p>
            )}
          </div>
        </div>
      ) : (
        <div className={cn('relative col-start-1 row-start-3 min-h-0', !side && 'col-span-2')}>
        <ScrollArea viewportRef={desk} sideways className="h-full bg-recessed" role="document" aria-label={title}>
        {grid ? (
          <div className="flex flex-wrap content-start justify-center" style={{ padding: GRID_INSET, columnGap: PAGE_GAP, rowGap: GRID_ROW_GAP }}>
            {sheets}
          </div>
        ) : (
          <div className="flex min-w-full w-max flex-col items-center" style={{ padding: PAGE_GAP, gap: PAGE_GAP }}>
            {sheets}
          </div>
        )}
        {failure && (
          <p role="alert" className="absolute inset-0 m-0 grid place-items-center text-muted-foreground">
            {failure}
          </p>
        )}
      </ScrollArea>
        {written?.back && (
          <button
            className="absolute top-3 left-3 flex h-7 items-center gap-1 rounded-md px-2 text-[12.5px] font-medium text-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)]"
            onClick={() => {
              if (writer?.go_back()) refresh();
              write();
            }}
          >
            <Icon svg={paperIcons.arrowLeft} size={15} />
            {tr('paper.link.back')}
          </button>
        )}
        </div>
      )}
      <footer className="col-span-2 row-start-4 flex min-w-0 items-center gap-4 border-t border-border px-3 text-[11.5px] text-muted-foreground">
        <span>{slides ? tr('slides.kind') : tr('paper.kind')}</span>
        {decked && <span>{tr('slides.slide_selected', { n: decked.selected + 1 })}</span>}
        {said && (
          <span role="alert" className="truncate text-[var(--danger)]">
            {said}
          </span>
        )}
        <span className="flex-1" />
        <span role="status">{busy || exporting ? tr('paper.laying_out') : writer?.dirty() || decked?.dirty ? tr('paper.unsaved') : tr('paper.saved')}</span>
        {slides ? (
          <span>{`${tr(pages.length === 1 ? 'slides.count.one' : 'slides.count.other', { n: pages.length })} · ${tr('slides.minutes', { n: minutes })}`}</span>
        ) : (
          <>
            {pages.length > 0 && <span>{tr('paper.page_of', { page: Math.min(current + 1, pages.length), pages: pages.length })}</span>}
            <span>{tr(words === 1 ? 'paper.words.one' : 'paper.words.other', { n: words })}</span>
          </>
        )}
        {slides ? (
          <span className="font-mono text-foreground">{percent(deck ? deckScale : stageScale)}</span>
        ) : (
        <DropdownMenu modal={false}>
            <DropdownMenuTrigger asChild>
              <button className={cn(STATUS_BUTTON, 'font-mono text-foreground')} aria-label={tr('paper.zoom')}>
                {percent(zoom)}
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent desk side="top" align="end">
              {ZOOM_LEVELS.map((level) => (
                <DropdownMenuItem desk key={level} onSelect={() => zoomTo(level)}>
                  <span>{percent(level)}</span>
                  {Math.abs(level - zoom) < 0.01 && <Icon svg={shellIcons.check} size={14} className="ml-auto" />}
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      </footer>
      {writer && (
        <input ref={pictures} type="file" accept={PICTURES} hidden onChange={(event) => void picturePicked(event)} />
      )}
      {writer && linking && (
        <LinkPicker
          writer={writer}
          at={linking}
          onDone={() => {
            setLinking(null);
            refresh();
            write();
          }}
          onClose={() => {
            setLinking(null);
            write();
          }}
        />
      )}
      {writer && broken && (
        <BrokenCard
          target={broken.target}
          at={broken.at}
          onRetarget={() => {
            setBroken(null);
            const at = broken.at;
            if (writer.start_link(true) !== undefined) setLinking(at);
          }}
          onRemove={() => {
            setBroken(null);
            if (writer.remove_broken()) refresh();
            write();
          }}
          onClose={() => setBroken(null)}
        />
      )}
      {presenter !== null && outline && (
        <Presenter
          name={outline[0]}
          start={presenter}
          slides={pages.map((page, i): PresenterSlide => ({ svg: page.svg, w: page.w, h: page.h, title: outline[1][i]?.title ?? '', notes: outline[1][i]?.notes ?? '', seconds: outline[1][i]?.seconds ?? 0 }))}
          onClose={() => setPresenter(null)}
        />
      )}
      {presenting !== null && (
        <div className="fixed inset-0 z-50">
          <Presenting reader={showReader ?? (reader as Reader)} presentation={item} dark={dark} start={presenting} onClose={stopPresenting} />
        </div>
      )}
    </div>
  );
}
