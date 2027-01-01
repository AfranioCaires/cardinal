import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { Icon } from '@/components/icon';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { Reader } from '../core';
import * as icons from '../home/icons';
import { tr } from '../i18n';
import styles from './Presenting.module.css';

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

const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;

/**
 * A presentation shown on the phone, as the GPUI phone app shows it (crates/cardinal/src/phone/presenting.rs): one
 * slide at a time over black, fitted to the screen, turned by a swipe that follows the finger, its controls a tap away.
 */
export function Presenting({
  reader,
  presentation,
  dark,
  start = 0,
  onClose,
}: {
  reader: Reader;
  presentation: string;
  dark: boolean;
  /** The slide shown first. */
  start?: number;
  onClose: () => void;
}) {
  const stage = useRef<HTMLDivElement>(null);
  const [slides, setSlides] = useState<Slide[]>([]);
  const [failure, setFailure] = useState('');
  const [index, setIndex] = useState(start);
  const [offset, setOffset] = useState(0);
  const [gliding, setGliding] = useState(false);
  const [controls, setControls] = useState(true);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const firstTimer = useRef(0);
  const swipe = useRef<{ x: number; y: number; last: number; at: number; velocity: number; moved: boolean } | null>(null);

  useEffect(() => {
    let live = true;
    (async () => {
      setFailure('');
      await new Promise((resolve) => requestAnimationFrame(() => setTimeout(resolve, 0)));
      if (!live) return;
      try {
        const today = new Date();
        const count = reader.present(presentation, dark, today.getFullYear(), today.getMonth() + 1, today.getDate());
        const next: Slide[] = [];
        for (let i = 0; i < count; i++) {
          const [w, h] = reader.page_size(i);
          next.push({ svg: reader.page(i) ?? '', w: w ?? 960, h: h ?? 540 });
        }
        setSlides(next);
        setIndex((index) => Math.min(index, Math.max(next.length - 1, 0)));
      } catch (error) {
        setFailure(error instanceof Error ? error.message : String(error));
      }
    })();
    return () => {
      live = false;
    };
  }, [reader, presentation, dark]);

  useEffect(() => {
    const target = stage.current;
    if (!target) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setSize({ w: entry.contentRect.width, h: entry.contentRect.height });
    });
    observer.observe(target);
    firstTimer.current = window.setTimeout(() => setControls(false), FIRST_SHOWN_MS);
    return () => {
      observer.disconnect();
      window.clearTimeout(firstTimer.current);
    };
  }, []);

  useEffect(() => {
    // With a keyboard the arrows, the space bar and the clicker's page keys turn the slides, and Escape ends the show.
    const keys = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      if (['ArrowRight', 'ArrowDown', 'PageDown', ' '].includes(event.key)) turn(1, 0);
      else if (['ArrowLeft', 'ArrowUp', 'PageUp'].includes(event.key)) turn(-1, 0);
      else if (event.key === 'Escape') onClose();
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  });

  function fitted(slide: Slide) {
    const scale = Math.min(size.w / slide.w, size.h / slide.h);
    return { w: slide.w * scale, h: slide.h * scale };
  }

  /** Turns `step` slides, gliding in from where the slide in view is; stays when there is none that way. */
  function turn(step: number, from = offset) {
    const next = index + step;
    setGliding(!reduced);
    if (next < 0 || next >= slides.length) {
      setOffset(0);
      return;
    }
    setIndex(next);
    setOffset(from + step * size.w);
    requestAnimationFrame(() => requestAnimationFrame(() => setOffset(0)));
  }

  function toggleControls() {
    window.clearTimeout(firstTimer.current);
    setControls((shown) => !shown);
  }

  function down(event: ReactPointerEvent) {
    if (event.button > 0) return;
    stage.current?.setPointerCapture(event.pointerId);
    setGliding(false);
    swipe.current = { x: event.clientX - offset, y: event.clientY, last: event.clientX, at: event.timeStamp, velocity: 0, moved: false };
  }

  function move(event: ReactPointerEvent) {
    const at = swipe.current;
    if (!at) return;
    const elapsed = Math.max(event.timeStamp - at.at, 1);
    at.velocity = (event.clientX - at.last) / elapsed;
    at.last = event.clientX;
    at.at = event.timeStamp;
    const moved = event.clientX - at.x;
    if (Math.abs(moved) > TAP_SLOP || Math.abs(event.clientY - at.y) > TAP_SLOP) at.moved = true;
    const pastEnd = (moved > 0 && index === 0) || (moved < 0 && index >= slides.length - 1);
    setOffset(pastEnd ? moved * PAST_END : moved);
  }

  function up() {
    const at = swipe.current;
    if (!at) return;
    swipe.current = null;
    if (!at.moved) {
      setOffset(0);
      toggleControls();
      return;
    }
    const step = offset < -size.w * TURNED || at.velocity < -FLING ? 1 : offset > size.w * TURNED || at.velocity > FLING ? -1 : 0;
    if (step) turn(step);
    else {
      setGliding(!reduced);
      setOffset(0);
    }
  }

  return (
    <div className={cn(styles.presenting, reduced && styles.reduced)}>
      <div className={styles.stage} ref={stage} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} role="presentation">
        {slides.map((slide, i) => {
          if (Math.abs(i - index) > 1) return null;
          const box = fitted(slide);
          return (
            <div key={i} className={cn(styles.slot, gliding && styles.gliding)} style={{ transform: `translateX(${(i - index) * size.w + offset}px)` }}>
              <div className={styles.slide} style={{ width: box.w, height: box.h }} dangerouslySetInnerHTML={{ __html: slide.svg }} />
            </div>
          );
        })}
      </div>
      {(failure || !slides.length) && (
        <p className={styles.notice} role={failure ? 'alert' : 'status'}>
          {failure || tr('phone.laying_out')}
        </p>
      )}
      <div className={cn(styles.controls, (controls || !!failure) && styles.shown)}>
        <Button variant="ghost" className={cn(styles.glass, styles.close)} aria-label={tr('phone.close')} title={tr('phone.close')} onClick={onClose}>
          <Icon svg={icons.close} size={22} />
        </Button>
        {slides.length > 0 && <span className={cn(styles.glass, styles.count)}>{`${index + 1} / ${slides.length}`}</span>}
        {slides.length > 1 && (
          <div className={cn(styles.glass, styles.arrows)}>
            <Button variant="ghost" size="icon" aria-label={tr('phone.back')} onClick={() => turn(-1)}>
              <Icon svg={icons.back} size={24} />
            </Button>
            <Button variant="ghost" size="icon" aria-label={tr('slides.presenter.next')} onClick={() => turn(1)}>
              <Icon svg={icons.forward} size={24} />
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}
