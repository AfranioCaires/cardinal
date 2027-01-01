import type { Sketch as Drawing } from '../core';

/** The box every kind's sketch is drawn in (cardinal-editor's SKETCH_W and SKETCH_H), so all share one scale. */
const SKETCH_W = 120;
const SKETCH_H = 70;

/**
 * The small drawing of a diagram kind in the colour of the text around it, at the scale that fits the sketch box in
 * `width` by `height` and centred, as the desktop's thumbnails; closed shapes are filled with `paper`.
 */
export function Sketch({ sketch, width, height, paper = 'var(--panel)' }: { sketch: Drawing; width: number; height: number; paper?: string }) {
  const [x, y, w, h] = sketch.extent;
  const scale = Math.min(width / SKETCH_W, height / SKETCH_H);
  const [viewW, viewH] = [width / scale, height / scale];
  const view = `${x + w / 2 - viewW / 2} ${y + h / 2 - viewH / 2} ${viewW} ${viewH}`;
  return (
    <svg width={width} height={height} viewBox={view} aria-hidden="true" className="block flex-none overflow-visible">
      {sketch.strokes.map((stroke, i) => {
        const points = [];
        for (let at = 0; at + 1 < stroke.points.length; at += 2) points.push(`${stroke.points[at]},${stroke.points[at + 1]}`);
        const shared = {
          points: points.join(' '),
          stroke: 'currentColor',
          strokeWidth: 1,
          vectorEffect: 'non-scaling-stroke' as const,
          strokeDasharray: stroke.dashed ? '3 3' : undefined,
        };
        return stroke.closed ? (
          <polygon key={i} {...shared} fill={stroke.solid ? 'currentColor' : paper} />
        ) : (
          <polyline key={i} {...shared} fill="none" />
        );
      })}
    </svg>
  );
}
