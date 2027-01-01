import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { ScrollArea } from '@/components/ui/scroll-area';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import type { Reader } from '../core';
import { tr } from '../i18n';
import * as homeIcons from '../home/icons';
import { shellIcons } from '../shell/icons';
import { barButton } from '../shell/TitleBar';
import { Presenting } from './Presenting';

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
}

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

function percent(zoom: number) {
  return `${Math.round(zoom * 100)}%`;
}

/**
 * A document or a presentation in a tab. A document shows as the desktop's paper view (crates/cardinal/src/paper.rs):
 * its pages one under the other at their printed size, in rows of thumbnails when zoomed far out, the page, the words
 * and the zoom in the status bar. A presentation shows as its slides view (crates/cardinal/src/slides): the filmstrip,
 * the slide fitted on the stage and its notes. It only reads: the editor of Fase 4 fills `toolbar` and writes on them.
 */
export function WideReader({
  reader,
  item,
  kind,
  title,
  dark,
  bar,
  toolbar,
}: {
  reader: Reader;
  /** The id of the document or the presentation in the file. */
  item: string;
  kind: 'paper' | 'presentation';
  title: string;
  dark: boolean;
  /** The title bar, given the buttons this view puts after the command palette's. */
  bar: (actions: ReactNode) => ReactNode;
  /** The row of tools over the pages, once documents can be edited. */
  toolbar?: ReactNode;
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
  const [zoom, setZoom] = useState(1);
  const [current, setCurrent] = useState(0);
  /** Where to scroll once the pages are drawn at a new zoom. */
  const scrollTo = useRef<{ left: number; top: number } | { page: number } | null>(null);
  const notes = useMemo(() => (kind === 'presentation' ? (JSON.parse(reader.notes(item)) as string[]) : []), [reader, item, kind]);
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
        const count = slides ? reader.present(item, dark, ...today()) : reader.lay_out(item, dark, ...today());
        const next: Page[] = [];
        for (let i = 0; i < count; i++) {
          const [w, h] = reader.page_size(i);
          next.push({ svg: reader.page(i) ?? '', w: w ?? 595, h: h ?? 842 });
        }
        setPages(next);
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
  }, [reader, item, dark, slides]);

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
      if (slides && !typing && !event.ctrlKey && !event.metaKey) {
        // The filmstrip's keys: the arrows and the page keys pick the slide before or after.
        if (['ArrowDown', 'ArrowRight', 'PageDown'].includes(event.key)) setCurrent((page) => Math.min(page + 1, Math.max(pages.length - 1, 0)));
        else if (['ArrowUp', 'ArrowLeft', 'PageUp'].includes(event.key)) setCurrent((page) => Math.max(page - 1, 0));
        else return;
        event.preventDefault();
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
      if (format === 'pdf') download(slides ? reader.slides_pdf(item, ...today()) : reader.pdf(item, ...today()), `${title}.pdf`, 'application/pdf');
      else download(reader.export_paper(item, format), `${title}.${format}`, format === 'md' ? 'text/markdown' : 'text/html');
    } catch (error) {
      console.error(error);
      setSaid(format === 'pdf' ? tr('paper.pdf.failed') : tr('workspace.export_failed', { error: error instanceof Error ? error.message : String(error) }));
    } finally {
      setExporting(false);
    }
  }

  const waiting = busy || exporting || !pages.length;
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
          </DropdownMenuContent>
        </DropdownMenu>
      ) : (
        <button className={barButton(true)} disabled={waiting} onClick={() => void exportAs('pdf')}>
          {tr('paper.export.generate_pdf')}
        </button>
      )}
    </>
  );

  const sheets = pages.map((page, i) => {
    const sheet = (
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
  const minutes = useMemo(() => (slides ? reader.minutes(item) : 0), [reader, item, slides]);
  const words = useMemo(() => (slides ? 0 : reader.words(item)), [reader, item, slides]);
  return (
    <div className="grid h-full grid-rows-[44px_auto_minmax(0,1fr)_28px] bg-[var(--chrome)] text-[13px] text-foreground">
      <header className="flex min-w-0 items-center border-b border-border bg-[var(--chrome)] px-3">{bar(actions)}</header>
      <div>{toolbar}</div>
      {slides ? (
        <div className="grid min-h-0 grid-cols-[196px_minmax(0,1fr)]">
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
        <ScrollArea viewportRef={desk} sideways className="bg-recessed" role="document" aria-label={title}>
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
      )}
      <footer className="flex min-w-0 items-center gap-4 border-t border-border px-3 text-[11.5px] text-muted-foreground">
        <span>{slides ? tr('slides.kind') : tr('paper.kind')}</span>
        {said && (
          <span role="alert" className="truncate text-[var(--danger)]">
            {said}
          </span>
        )}
        <span className="flex-1" />
        <span role="status">{busy || exporting ? tr('paper.laying_out') : tr('paper.saved')}</span>
        {slides ? (
          <span>{`${tr(pages.length === 1 ? 'slides.count.one' : 'slides.count.other', { n: pages.length })} · ${tr('slides.minutes', { n: minutes })}`}</span>
        ) : (
          <>
            {pages.length > 0 && <span>{tr('paper.page_of', { page: Math.min(current + 1, pages.length), pages: pages.length })}</span>}
            <span>{tr(words === 1 ? 'paper.words.one' : 'paper.words.other', { n: words })}</span>
          </>
        )}
        {slides ? (
          <span className="font-mono text-foreground">{percent(stageScale)}</span>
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
      {presenting !== null && (
        <div className="fixed inset-0 z-50">
          <Presenting reader={reader} presentation={item} dark={dark} start={presenting} onClose={stopPresenting} />
        </div>
      )}
    </div>
  );
}
