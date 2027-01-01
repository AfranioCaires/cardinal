import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type TouchEvent as ReactTouchEvent } from 'react';
import { Icon } from '@/components/icon';
import { Button } from '@/components/ui/button';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import type { Reader } from '../core';
import * as icons from '../home/icons';
import { tr } from '../i18n';
import styles from './DocumentReader.module.css';

/** Side margin of the phone screens, and the gap between pages. */
const MARGIN = 16;
const GAP = 16;
/** The widest a page is shown before it is enlarged, so a wide window does not blow it up. */
const WIDEST_PAGE = 840;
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

/** Lets a notice paint before work that holds the main thread. */
function nextPaint() {
  return new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
}

function today() {
  const date = new Date();
  return [date.getFullYear(), date.getMonth() + 1, date.getDate()] as const;
}

/**
 * A document read on the phone, as the GPUI phone app shows it (crates/cardinal/src/phone/reader.rs): its pages as
 * they print, one under the other at the width of the screen, the page number shown while they scroll, a pinch or a
 * double tap to enlarge them.
 */
export function DocumentReader({
  reader,
  paper,
  title,
  dark,
  onBack,
  onPresent,
}: {
  reader: Reader;
  paper: string;
  title: string;
  dark: boolean;
  onBack: () => void;
  /** Shows the project's presentation; absent when it has none. */
  onPresent?: () => void;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const [pages, setPages] = useState<Page[]>([]);
  const [failure, setFailure] = useState('');
  const [busy, setBusy] = useState(true);
  const [exporting, setExporting] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [room, setRoom] = useState(0);
  const [current, setCurrent] = useState(1);
  const [pageShown, setPageShown] = useState(false);
  const hideTimer = useRef(0);
  const lastTap = useRef<{ at: number; x: number; y: number } | null>(null);
  const pinch = useRef<{ distance: number; zoom: number; x: number; y: number } | null>(null);
  /** Where to scroll once the pages are drawn at a new zoom or width. */
  const scrollTo = useRef<{ left: number; top: number } | { share: number } | null>(null);
  const zoomNow = useRef(zoom);
  zoomNow.current = zoom;

  const shares = typeof navigator.canShare === 'function';
  const width = Math.min(Math.max(room - 2 * MARGIN, 1), WIDEST_PAGE) * zoom;
  const heights = pages.map((page) => (page.h * width) / page.w);
  const notice = failure || (busy || exporting ? tr('phone.laying_out') : '');

  useEffect(() => {
    let live = true;
    (async () => {
      setBusy(true);
      setFailure('');
      await nextPaint();
      if (!live) return;
      try {
        const count = reader.lay_out(paper, dark, ...today());
        const next: Page[] = [];
        for (let i = 0; i < count; i++) {
          const [w, h] = reader.page_size(i);
          next.push({ svg: reader.page(i) ?? '', w: w ?? 595, h: h ?? 842 });
        }
        setPages(next);
      } catch (error) {
        setFailure(tr('paper.layout_failed', { error: error instanceof Error ? error.message : String(error) }));
      } finally {
        setBusy(false);
      }
    })();
    return () => {
      live = false;
    };
  }, [reader, paper, dark]);

  useLayoutEffect(() => {
    const target = scroller.current;
    const wanted = scrollTo.current;
    if (!target || !wanted) return;
    scrollTo.current = null;
    if ('share' in wanted) target.scrollTo(0, wanted.share * target.scrollHeight);
    else target.scrollTo(Math.max(wanted.left, 0), Math.max(wanted.top, 0));
  });

  /** Sets the zoom to `next`, keeping what is under `x`, `y` (pixels from the pages' corner of the view) there. */
  function zoomTo(next: number, x: number, y: number) {
    const target = scroller.current;
    if (!target) return;
    const clamped = Math.min(Math.max(next, 1), MOST_ZOOM);
    const factor = clamped / zoomNow.current;
    scrollTo.current = { left: (target.scrollLeft + x) * factor - x, top: (target.scrollTop + y) * factor - y };
    zoomNow.current = clamped;
    setZoom(clamped);
  }

  function local(touch: { clientX: number; clientY: number }) {
    const box = scroller.current?.getBoundingClientRect();
    return { x: touch.clientX - (box?.left ?? 0), y: touch.clientY - (box?.top ?? 0) };
  }

  useEffect(() => {
    const target = scroller.current;
    if (!target) return;
    // Turned on its side, the phone goes on showing the same part of the document.
    let seen = 0;
    const observer = new ResizeObserver(() => {
      const next = target.clientWidth;
      if (seen && next !== seen && target.scrollHeight > 0) scrollTo.current = { share: target.scrollTop / target.scrollHeight };
      seen = next;
      setRoom(next);
    });
    observer.observe(target);
    // A pinch is kept from scrolling the page, which React's passive touch listeners cannot do.
    const move = (event: TouchEvent) => {
      const [a, b] = event.touches;
      const at = pinch.current;
      if (!at || event.touches.length !== 2 || !a || !b) return;
      event.preventDefault();
      const distance = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
      const mid = local({ clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2 });
      zoomTo((at.zoom * distance) / Math.max(at.distance, 1), mid.x, mid.y);
      const wanted = scrollTo.current;
      if (wanted && 'left' in wanted) scrollTo.current = { left: wanted.left + at.x - mid.x, top: wanted.top + at.y - mid.y };
      pinch.current = { ...at, x: mid.x, y: mid.y };
    };
    target.addEventListener('touchmove', move, { passive: false });
    return () => {
      observer.disconnect();
      target.removeEventListener('touchmove', move);
      window.clearTimeout(hideTimer.current);
    };
  }, []);

  function touchStart(event: ReactTouchEvent) {
    const a = event.touches[0];
    const b = event.touches[1];
    if (event.touches.length === 2 && a && b) {
      const at = local({ clientX: (a.clientX + b.clientX) / 2, clientY: (a.clientY + b.clientY) / 2 });
      pinch.current = { distance: Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), zoom: zoomNow.current, ...at };
    }
  }

  function touchEnd(event: ReactTouchEvent) {
    if (event.touches.length >= 2 || !pinch.current) return;
    pinch.current = null;
    if (zoomNow.current < ZOOM_SLOP) zoomTo(1, 0, 0);
  }

  /** A double tap enlarges the pages around the finger, or shows them at the width of the screen again. */
  function tapped(event: ReactPointerEvent) {
    const at = local(event);
    const last = lastTap.current;
    const double = !!last && event.timeStamp - last.at < DOUBLE_TAP_MS && Math.hypot(at.x - last.x, at.y - last.y) < DOUBLE_TAP_SLOP;
    lastTap.current = double ? null : { at: event.timeStamp, ...at };
    if (double) zoomTo(zoomNow.current > ZOOM_SLOP ? 1 : DOUBLE_TAP_ZOOM, at.x, at.y);
  }

  function scrolled() {
    const target = scroller.current;
    if (!target) return;
    const middle = target.scrollTop + target.clientHeight / 2;
    let top = MARGIN * zoom;
    let page = pages.length;
    for (let i = 0; i < heights.length; i++) {
      top += (heights[i] ?? 0) + GAP * zoom;
      if (middle < top) {
        page = i + 1;
        break;
      }
    }
    setCurrent(page);
    setPageShown(true);
    window.clearTimeout(hideTimer.current);
    hideTimer.current = window.setTimeout(() => setPageShown(false), PAGE_SHOWN_MS);
  }

  /** Writes the document as a PDF and hands it to the phone's share sheet, or downloads it. */
  async function exportPdf(share: boolean) {
    setExporting(true);
    await nextPaint();
    try {
      const bytes = reader.pdf(paper, ...today());
      const name = `${title}.pdf`;
      const file = new File([new Uint8Array(bytes)], name, { type: 'application/pdf' });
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
        setFailure(tr('phone.share_failed'));
      }
    } finally {
      setExporting(false);
    }
  }

  return (
    <div className={styles.reader}>
      <div className={styles.top}>
        <Button variant="ghost" size="icon" aria-label={tr('phone.back')} title={tr('phone.back')} onClick={onBack}>
          <Icon svg={icons.back} size={24} />
        </Button>
        <span className={styles.name}>{title}</span>
        <DropdownMenu modal={false}>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" size="icon" aria-label={tr('phone.more')} title={tr('phone.more')}>
              <Icon svg={icons.more} size={22} />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" sideOffset={2} alignOffset={8}>
            {onPresent && (
              <DropdownMenuItem onSelect={onPresent}>
                <Icon svg={icons.play} />
                <span>{tr('phone.present')}</span>
              </DropdownMenuItem>
            )}
            {shares && (
              <DropdownMenuItem onSelect={() => exportPdf(true)}>
                <Icon svg={icons.share} />
                <span>{tr('phone.share')}</span>
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onSelect={() => exportPdf(false)}>
              <Icon svg={icons.download} />
              <span>{tr('phone.export_pdf')}</span>
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <div className={styles.desk}>
        <div
          className={styles.pages}
          ref={scroller}
          onScroll={scrolled}
          onTouchStart={touchStart}
          onTouchEnd={touchEnd}
          onTouchCancel={touchEnd}
          onPointerUp={tapped}
          role="document"
        >
          <div
            className={styles.column}
            style={{
              width: room * zoom,
              padding: `${MARGIN * zoom}px ${MARGIN * zoom}px calc(env(safe-area-inset-bottom) + ${MARGIN * zoom}px)`,
              gap: GAP * zoom,
            }}
          >
            {pages.map((page, i) => (
              <div key={i} className={styles.page} style={{ width, height: heights[i] }} dangerouslySetInnerHTML={{ __html: page.svg }} />
            ))}
          </div>
        </div>
        {notice ? (
          <p className={cn(styles.pill, styles.notice, failure && styles.failure)} role={failure ? 'alert' : 'status'}>
            {notice}
          </p>
        ) : (
          pageShown && pages.length > 1 && <p className={cn(styles.pill, styles.count)}>{`${current} / ${pages.length}`}</p>
        )}
      </div>
    </div>
  );
}
