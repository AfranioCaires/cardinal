import { useEffect, useState } from 'react';
import { tr } from '../i18n';

// The desktop's frame meter (crates/cardinal/src/devmeter/on.rs), in a corner of the canvas: the frames drawn in the
// last second, the mean and the worst time one took, and the memory the page holds. A frame is a paint of the
// canvas; the page draws only when something changes, so the rate falls to zero while it rests.

/** How far back the figures look, in milliseconds. */
const WINDOW = 1000;
/** How often the corner is refreshed while it changes: figures redrawn on every frame would flicker past unread. */
const TICK = 250;

/** When each frame of the last second began and how long it took, in milliseconds. */
const frames: [number, number][] = [];

/** Counts a frame that began at `began` (from `performance.now()`) and has just ended. */
export function frameDrawn(began: number) {
  const now = performance.now();
  frames.push([began, now - began]);
  while (frames.length > 0 && now - (frames[0]?.[0] ?? now) > WINDOW) frames.shift();
}

/** The memory the page's script holds, in megabytes, where the browser tells it. */
function memory(): number | null {
  const used = (performance as Performance & { memory?: { usedJSHeapSize: number } }).memory?.usedJSHeapSize;
  return used === undefined ? null : Math.round(used / (1024 * 1024));
}

interface Shown {
  rate: string;
  mean: string;
  worst: string;
  megabytes: number | null;
}

function figures(megabytes: number | null): Shown {
  const now = performance.now();
  const recent = frames.filter(([began]) => now - began <= WINDOW).map(([, cost]) => cost);
  const rate = String(recent.length);
  if (recent.length === 0) return { rate, mean: '-', worst: '-', megabytes };
  const mean = recent.reduce((sum, cost) => sum + cost, 0) / recent.length;
  return { rate, mean: mean.toFixed(1), worst: Math.max(...recent).toFixed(1), megabytes };
}

function Cell({ value, unit }: { value: string; unit: string }) {
  return (
    <span className="flex items-baseline gap-1">
      <span className="font-mono text-foreground">{value}</span>
      <span className="text-muted-foreground">{unit}</span>
    </span>
  );
}

/** The meter, `right` pixels from the canvas's right edge: left of the minimap when it shows. */
export function FrameMeter({ right }: { right: number }) {
  const [shown, setShown] = useState(() => figures(memory()));
  useEffect(() => {
    let ticks = 0;
    const timer = setInterval(() => {
      ticks += 1;
      // The memory is read once a second, every fourth tick.
      setShown((before) => {
        const next = figures(ticks % 4 === 0 ? memory() : before.megabytes);
        const same = before.rate === next.rate && before.mean === next.mean && before.worst === next.worst && before.megabytes === next.megabytes;
        return same ? before : next;
      });
    }, TICK);
    return () => clearInterval(timer);
  }, []);
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none absolute bottom-3 flex items-baseline gap-2 rounded-[4px] border border-[var(--hairline)] bg-[var(--raised)] px-2 py-1 text-[11.5px] leading-4"
      style={{ right }}
    >
      <Cell value={shown.rate} unit="fps" />
      <Cell value={shown.mean} unit="ms" />
      <Cell value={shown.worst} unit={`ms ${tr('devmeter.worst')}`} />
      {shown.megabytes !== null && <Cell value={String(shown.megabytes)} unit="MB" />}
    </div>
  );
}
