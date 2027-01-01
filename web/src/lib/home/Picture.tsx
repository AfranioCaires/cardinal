import { useEffect, useRef } from 'react';
import { open, themeKey, type Reader, type Shape } from '../core';
import { Images, paint } from '../painter';

/** The margin around a diagram in its picture, in diagram units, as in an exported picture. */
const EDGE = 24;
/** The thinnest line the painter draws, in pixels: a thinner one is faded by as much as it is widened. */
const MIN_STROKE = 0.75;

/** `color` (`#rrggbbaa`) with its alpha times `share`, at most 1. */
function faded(color: string, share: number): string {
  if (share >= 1 || !/^#[0-9a-f]{8}$/i.test(color)) return color;
  const alpha = Math.round(parseInt(color.slice(7), 16) * Math.max(share, 0));
  return color.slice(0, 7) + alpha.toString(16).padStart(2, '0');
}

/** A diagram of the `.cardinal` text `text` drawn whole in a box `width` by `height`, `margin` pixels inside it. */
export function Picture({ text, dark, width, height, margin }: { text: string; dark: boolean; width: number; height: number; margin: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  // The core draws in the theme family chosen, so a new one draws the picture again.
  const theme = themeKey();

  useEffect(() => {
    let reader: Reader | null = null;
    let model = '';
    const draw = () => {
      const target = canvas.current;
      if (!reader || !model || !target) return;
      const ratio = window.devicePixelRatio || 1;
      target.width = Math.round(width * ratio);
      target.height = Math.round(height * ratio);
      const ctx = target.getContext('2d');
      if (!ctx) return;
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      ctx.clearRect(0, 0, width, height);
      const bounds = reader.bounds(model, dark);
      if (bounds.length < 4) return;
      const [x0 = 0, y0 = 0, w0 = 0, h0 = 0] = bounds;
      const [x, y, w, h] = [x0 - EDGE, y0 - EDGE, w0 + 2 * EDGE, h0 + 2 * EDGE];
      const zoom = Math.min((width - margin * 2) / Math.max(w, 1), (height - margin * 2) / Math.max(h, 1), 1);
      const view = { ox: (width - w * zoom) / 2 - x * zoom, oy: (height - h * zoom) / 2 - y * zoom, zoom };
      const shapes: Shape[] = JSON.parse(reader.scene(model, x, y, w, h, zoom, dark));
      for (const shape of shapes) {
        if ('stroke' in shape && shape.stroke) shape.stroke.color = faded(shape.stroke.color, (shape.stroke.width * zoom) / MIN_STROKE);
      }
      paint(ctx, shapes, view, images);
    };
    const images = new Images(
      (key) => reader?.image(key) ?? undefined,
      () => draw(),
    );
    try {
      reader = open(new TextEncoder().encode(text));
      model = JSON.parse(reader.models()).find((entry: { kind: string }) => entry.kind !== 'paper')?.id ?? '';
    } catch (error) {
      console.error(error);
    }
    draw();
    return () => {
      reader?.free();
      reader = null;
    };
  }, [text, dark, width, height, margin, theme]);

  return <canvas ref={canvas} className="block" style={{ width, height }} aria-hidden="true" />;
}
