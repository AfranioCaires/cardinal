import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/icon';
import { cn } from '@/lib/utils';
import * as homeIcons from '../home/icons';
import { tr } from '../i18n';
import { paperIcons } from '../paper/icons';
import type { SlidePage } from './SlideEditor';

// Presenter mode (crates/cardinal/src/slides/presenter.rs): the presenter's view over the window (the slide on
// screen, what comes next, the notes in large type, the timer and the clock) and the audience's window with the
// slide alone. B blanks the audience's screen, and the laser draws a dot there where the pointer is over the
// presenter's slide.

/** Width of the presenter's right column, with the timer and the next slide (presenter.rs `SIDE_W`). */
const SIDE_W = 280;
/** Type size of the notes, and the steps the zoom buttons take it through (presenter.rs `NOTES_SIZE`). */
const NOTES_SIZE = 24;
const NOTES_LEAST = 16;
const NOTES_MOST = 40;
const NOTES_STEP = 4;
/** The diameter of the laser pointer's dot, centred on the pointer (presenter.rs `LASER`). */
const LASER = 16;

export interface PresenterSlide extends SlidePage {
  title: string;
  notes: string;
  /** Planned seconds of the slide; 0 for none. */
  seconds: number;
}

function clock(seconds: number) {
  const whole = Math.max(Math.floor(seconds), 0);
  return `${String(Math.floor(whole / 60)).padStart(2, '0')}:${String(whole % 60).padStart(2, '0')}`;
}

/** Draws the slide `svg` fitted over black in the audience's window, or black alone with `blank`. */
function paintAudience(audience: Window, svg: string, blank: boolean) {
  const page = audience.document;
  if (!page.body) return;
  page.title = tr('slides.kind');
  page.body.style.cssText = 'margin:0;background:#000;height:100vh;display:grid;place-items:center;overflow:hidden';
  page.body.innerHTML = blank ? '' : svg;
  const drawing = page.body.querySelector('svg');
  drawing?.setAttribute('style', 'max-width:100vw;max-height:100vh;width:100vw;height:100vh');
}

/** Draws the laser's dot at `pointer` (shares of the slide's width and height) over the slide fitted in the audience's
 * window, or takes it away with `null`. */
function paintLaser(audience: Window, slide: SlidePage, pointer: [number, number] | null) {
  const page = audience.document;
  if (!page.body) return;
  let dot = page.getElementById('laser');
  if (!pointer) {
    dot?.remove();
    return;
  }
  if (!dot) {
    dot = page.createElement('div');
    dot.id = 'laser';
    page.body.appendChild(dot);
  }
  const look = getComputedStyle(document.documentElement);
  const fit = Math.min(audience.innerWidth / slide.w, audience.innerHeight / slide.h);
  const [w, h] = [slide.w * fit, slide.h * fit];
  const left = (audience.innerWidth - w) / 2 + pointer[0] * w - LASER / 2;
  const top = (audience.innerHeight - h) / 2 + pointer[1] * h - LASER / 2;
  dot.style.cssText = `position:fixed;pointer-events:none;left:${left}px;top:${top}px;width:${LASER}px;height:${LASER}px;border-radius:50%;background:${look.getPropertyValue('--accent')};box-shadow:0 0 0 6px ${look.getPropertyValue('--accent-wash')}`;
}

export function Presenter({ name, slides, start, onClose }: { name: string; slides: PresenterSlide[]; start: number; onClose: () => void }) {
  const [index, setIndex] = useState(Math.min(start, Math.max(slides.length - 1, 0)));
  const [blank, setBlank] = useState(false);
  const [notesSize, setNotesSize] = useState(NOTES_SIZE);
  const [now, setNow] = useState(() => Date.now());
  const [alone, setAlone] = useState(false);
  const [laser, setLaser] = useState(false);
  const [pointer, setPointer] = useState<[number, number] | null>(null);
  const started = useRef(Date.now());
  const audience = useRef<Window | null>(null);
  const slide = slides[index];
  const next = slides[index + 1];

  useEffect(() => {
    // The audience's window opens with the show; a browser that blocks it leaves the presenter's view alone.
    const opened = window.open('', 'cardinal-audience', 'popup,width=1280,height=720');
    audience.current = opened;
    setAlone(!opened);
    const tick = window.setInterval(() => setNow(Date.now()), 1000);
    return () => {
      window.clearInterval(tick);
      opened?.close();
    };
  }, []);

  useEffect(() => {
    const target = audience.current;
    if (target && !target.closed && slide) paintAudience(target, slide.svg, blank);
  }, [slide, blank]);

  useEffect(() => {
    const target = audience.current;
    if (target && !target.closed && slide) paintLaser(target, slide, laser && !blank ? pointer : null);
  }, [slide, blank, laser, pointer]);

  const turn = (step: number) => setIndex((at) => Math.min(Math.max(at + step, 0), slides.length - 1));

  useEffect(() => {
    const keys = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      if (['ArrowRight', 'ArrowDown', 'PageDown', ' '].includes(event.key)) turn(1);
      else if (['ArrowLeft', 'ArrowUp', 'PageUp'].includes(event.key)) turn(-1);
      else if (event.key === 'b' || event.key === 'B') setBlank((was) => !was);
      else if (event.key === 'Escape') onClose();
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  });

  const elapsed = (now - started.current) / 1000;
  const planned = slides.reduce((sum, s) => sum + s.seconds, 0);
  const plannedLeft = slides.slice(index).reduce((sum, s) => sum + s.seconds, 0);
  const left = Math.max(planned - elapsed, 0);
  const behind = planned > 0 && left < plannedLeft;
  const room = { w: window.innerWidth - SIDE_W - 72, h: window.innerHeight * 0.42 };
  const fit = (page: SlidePage | undefined, w: number, h: number) => (page ? Math.max(Math.min(w / page.w, h / page.h), 0.05) : 1);
  const scale = fit(slide, room.w, room.h);
  const nextScale = fit(next, SIDE_W, SIDE_W);
  const label = (text: string) => <span className="text-[11.5px] leading-4 font-medium text-muted-foreground uppercase">{text}</span>;
  const chip = (text: string) => <span className="rounded-[4px] bg-[var(--raised)] px-2 font-mono text-[11px] leading-5">{text}</span>;
  const time = new Date(now).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  const iconButton = (icon: string, labelText: string, on: boolean, click: () => void) => (
    <button aria-label={labelText} title={labelText} aria-pressed={on} className="grid size-7 place-items-center rounded-md transition-colors duration-[120ms] hover:bg-[var(--hover)] aria-pressed:bg-[var(--selected)]" onClick={click}>
      <Icon svg={icon} size={16} />
    </button>
  );

  return (
    <div className="fixed inset-0 z-50 flex flex-col bg-[var(--chrome)] text-[13px] text-foreground" role="dialog" aria-label={tr('slides.presenter.title')}>
      <header className="flex h-12 flex-none items-center gap-2 px-4">
        {label(tr('slides.presenter.title'))}
        <span className="text-[var(--text-faint)]">/</span>
        <span className="font-semibold">{name}</span>
        <span className="flex-1" />
        {alone && <span className="text-[12.5px] text-muted-foreground">{tr('slides.presenter.no_audience')}</span>}
        <button className="h-7 rounded-md border border-input bg-[var(--raised)] px-3 text-[12.5px] font-medium transition-colors duration-[120ms] hover:bg-[var(--hover)]" onClick={onClose}>
          {tr('slides.presenter.end')}
        </button>
      </header>
      <div className="flex min-h-0 flex-1 flex-col gap-6 p-8">
        <div className="flex gap-6">
          <div className="flex min-w-0 flex-1 flex-col gap-2">
            <div className="flex items-center gap-2">
              {label(tr('slides.presenter.now'))}
              {chip(`${index + 1} / ${slides.length}`)}
            </div>
            {slide && (
              <div
                className={cn('flex-none overflow-hidden rounded-[4px] [&>svg]:block [&>svg]:h-full [&>svg]:w-full', blank && 'opacity-40')}
                style={{ width: slide.w * scale, height: slide.h * scale }}
                onPointerMove={(event) => {
                  if (!laser) return;
                  const box = event.currentTarget.getBoundingClientRect();
                  setPointer([(event.clientX - box.left) / Math.max(box.width, 1), (event.clientY - box.top) / Math.max(box.height, 1)]);
                }}
                onPointerLeave={() => setPointer(null)}
                dangerouslySetInnerHTML={{ __html: slide.svg }}
              />
            )}
            <div className="flex gap-1 pt-1">
              {slides.map((_, i) => (
                <span key={i} className={cn('h-[3px] flex-1 rounded-[3px]', i < index ? 'bg-[var(--text)]' : i === index ? 'bg-[var(--accent)]' : 'bg-[var(--hairline)]')} />
              ))}
            </div>
          </div>
          <div className="flex flex-none flex-col gap-2" style={{ width: SIDE_W }}>
            {label(tr('slides.presenter.elapsed'))}
            <span className="font-mono text-[32px] leading-10">{clock(elapsed)}</span>
            <span className="text-[12.5px] text-muted-foreground">{tr('slides.presenter.of_now', { planned: clock(planned), now: time })}</span>
            {planned > 0 && <span className={cn('text-[12.5px]', behind ? 'text-[var(--warning)]' : 'text-muted-foreground')}>{tr('slides.presenter.left', { left: clock(left), planned: clock(plannedLeft) })}</span>}
            <span className="h-3" />
            {label(tr('slides.presenter.next'))}
            {next ? (
              <>
                <div className="overflow-hidden rounded-[4px] shadow-[0_0_0_1px_var(--hairline)] [&>svg]:block [&>svg]:h-full [&>svg]:w-full" style={{ width: next.w * nextScale, height: next.h * nextScale }} dangerouslySetInnerHTML={{ __html: next.svg }} />
                <span className="flex gap-2 text-[12.5px]">
                  <span className="font-mono text-muted-foreground">{String(index + 2).padStart(2, '0')}</span>
                  {next.title}
                </span>
              </>
            ) : (
              <span className="text-[12.5px] text-muted-foreground">{tr('slides.presenter.last')}</span>
            )}
          </div>
        </div>
        <div className="flex min-h-0 flex-1 flex-col gap-2">
          <div className="flex items-center">
            {label(tr('slides.notes_of', { n: index + 1 }))}
            <span className="flex-1" />
            {iconButton(paperIcons.minus, tr('slides.presenter.smaller'), false, () => setNotesSize((size) => Math.max(size - NOTES_STEP, NOTES_LEAST)))}
            {iconButton(homeIcons.plus, tr('slides.presenter.larger'), false, () => setNotesSize((size) => Math.min(size + NOTES_STEP, NOTES_MOST)))}
          </div>
          <p className="m-0 min-h-0 flex-1 overflow-y-auto whitespace-pre-wrap" style={{ fontSize: notesSize, lineHeight: 1.4 }}>
            {slide?.notes ?? ''}
          </p>
        </div>
      </div>
      <footer className="flex h-14 flex-none items-center gap-2 border-t border-[var(--hairline)] px-4">
        <button className="flex h-7 items-center gap-1 rounded-md px-2 text-[12.5px] font-medium transition-colors duration-[120ms] hover:bg-[var(--hover)]" onClick={() => turn(-1)}>
          <Icon svg={homeIcons.back} size={15} />
          {tr('slides.presenter.back')}
        </button>
        <button className="h-7 rounded-md bg-primary px-3 text-[12.5px] font-medium text-primary-foreground" onClick={() => turn(1)}>
          {tr('slides.presenter.forward')}
        </button>
        <kbd className="flex h-[18px] items-center rounded-[4px] bg-[var(--recessed)] px-1 font-mono text-[11px] leading-[14px] text-muted-foreground">{tr('slides.presenter.space')}</kbd>
        <span className="flex-1" />
        {iconButton(paperIcons.crosshair, tr('slides.presenter.laser'), laser, () => {
          setLaser((was) => !was);
          setPointer(null);
        })}
        {iconButton(paperIcons.eyeOff, tr('slides.presenter.blank'), blank, () => setBlank((was) => !was))}
      </footer>
    </div>
  );
}
