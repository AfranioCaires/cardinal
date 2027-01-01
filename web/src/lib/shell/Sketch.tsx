import type { Sketch as Drawing } from '../core';

/** The small drawing of a diagram kind, in the colour of the text around it, fitted `width` by `height`. */
export function Sketch({ sketch, width, height }: { sketch: Drawing; width: number; height: number }) {
  const [x, y, w, h] = sketch.extent;
  return (
    <svg width={width} height={height} viewBox={`${x - 2} ${y - 2} ${w + 4} ${h + 4}`} aria-hidden="true" className="block flex-none">
      {sketch.strokes.map((stroke, i) => {
        const points = [];
        for (let at = 0; at + 1 < stroke.points.length; at += 2) points.push(`${stroke.points[at]},${stroke.points[at + 1]}`);
        const shared = {
          points: points.join(' '),
          stroke: 'currentColor',
          strokeWidth: 1.25,
          vectorEffect: 'non-scaling-stroke' as const,
          strokeDasharray: stroke.dashed ? '3 2' : undefined,
          strokeLinejoin: 'round' as const,
        };
        return stroke.closed ? (
          <polygon key={i} {...shared} fill={stroke.solid ? 'currentColor' : 'var(--chrome)'} />
        ) : (
          <polyline key={i} {...shared} fill="none" />
        );
      })}
    </svg>
  );
}
