import type { Line, Piece, Shape } from './core';

/** Pan and zoom: a diagram point (x, y) is drawn at CSS pixel (ox + x * zoom, oy + y * zoom). */
export interface View {
  ox: number;
  oy: number;
  zoom: number;
}

/** The thinnest line painted, in CSS pixels, as on the desktop canvas. */
const MIN_STROKE = 0.75;
/** Text line height over font size, as on the desktop canvas. */
const LINE_HEIGHT = 1.3;

/** Images by key, loaded on first use; `redraw` runs when one finishes loading. */
export class Images {
  private images = new Map<string, HTMLImageElement>();
  constructor(
    private url: (key: string) => string | undefined,
    private redraw: () => void,
  ) {}

  get(key: string): HTMLImageElement | undefined {
    let image = this.images.get(key);
    if (!image) {
      image = new Image();
      const src = this.url(key);
      if (src) {
        image.onload = () => this.redraw();
        image.src = src;
      }
      this.images.set(key, image);
    }
    return image.complete && image.naturalWidth > 0 ? image : undefined;
  }
}

function fontOf(piece: Piece, px: number): string {
  const style = piece.italic ? 'italic ' : '';
  const weight = piece.bold ? 600 : 400;
  return `${style}${weight} ${px}px "${piece.font}", Inter, sans-serif`;
}

function stroke(ctx: CanvasRenderingContext2D, line: Line, zoom: number) {
  ctx.strokeStyle = line.color;
  ctx.lineWidth = Math.max(line.width * zoom, MIN_STROKE);
  if (line.dash) {
    ctx.setLineDash([line.dash[0] * zoom, line.dash[1] * zoom]);
    ctx.lineCap = line.dash[0] < 2 ? 'round' : 'butt';
  } else {
    ctx.setLineDash([]);
    ctx.lineCap = 'butt';
  }
  ctx.stroke();
}

function text(ctx: CanvasRenderingContext2D, shape: Extract<Shape, { k: 'text' }>, view: View) {
  const px = shape.size * view.zoom;
  const widths = shape.pieces.map((piece) => {
    ctx.font = fontOf(piece, px);
    return ctx.measureText(piece.text).width;
  });
  const total = widths.reduce((sum, w) => sum + w, 0);
  const left = view.ox + shape.x * view.zoom;
  const width = shape.w * view.zoom;
  let x = shape.align === 'left' ? left : shape.align === 'center' ? left + (width - total) / 2 : left + width - total;
  const center = view.oy + (shape.y + shape.h / 2) * view.zoom;
  const lineHeight = px * LINE_HEIGHT;
  const thickness = Math.max(px / 14, 1);
  shape.pieces.forEach((piece, i) => {
    ctx.font = fontOf(piece, px);
    const metrics = ctx.measureText(piece.text);
    const ascent = metrics.fontBoundingBoxAscent;
    const descent = metrics.fontBoundingBoxDescent;
    // The desktop centres the font's ascent and descent in the line box; the baseline follows from that.
    const baseline = center + (ascent - descent) / 2;
    const w = widths[i] ?? 0;
    if (piece.highlight) {
      ctx.fillStyle = piece.highlight;
      ctx.fillRect(x, center - lineHeight / 2, w, lineHeight);
    }
    ctx.fillStyle = piece.color;
    ctx.fillText(piece.text, x, baseline);
    if (piece.underline) ctx.fillRect(x, baseline + thickness, w, thickness);
    if (piece.strike) ctx.fillRect(x, baseline - ascent * 0.3, w, thickness);
    x += w;
  });
}

/** Paints `shapes` into `ctx`, whose transform maps CSS pixels to device pixels. */
export function paint(ctx: CanvasRenderingContext2D, shapes: Shape[], view: View, images: Images) {
  const z = view.zoom;
  const sx = (x: number) => view.ox + x * z;
  const sy = (y: number) => view.oy + y * z;
  ctx.textBaseline = 'alphabetic';
  ctx.textAlign = 'left';
  ctx.lineJoin = 'round';
  let clips = 0;
  for (const shape of shapes) {
    switch (shape.k) {
      case 'rect': {
        const [x, y, w, h] = [sx(shape.x), sy(shape.y), shape.w * z, shape.h * z];
        const radius = Math.min(shape.radius * z, w / 2, h / 2);
        if (shape.fill) {
          ctx.beginPath();
          ctx.roundRect(x, y, w, h, radius);
          ctx.fillStyle = shape.fill;
          ctx.fill();
        }
        if (shape.stroke) {
          ctx.beginPath();
          if (shape.stroke.dash) {
            ctx.roundRect(x, y, w, h, radius);
          } else {
            // A solid outline sits inside the box, as the desktop's quad border does.
            const inset = Math.max(shape.stroke.width * z, MIN_STROKE) / 2;
            ctx.roundRect(x + inset, y + inset, w - inset * 2, h - inset * 2, Math.max(radius - inset, 0));
          }
          stroke(ctx, shape.stroke, z);
        }
        break;
      }
      case 'ellipse': {
        const [rx, ry] = [(shape.w * z) / 2, (shape.h * z) / 2];
        const [cx, cy] = [sx(shape.x) + rx, sy(shape.y) + ry];
        if (shape.fill) {
          ctx.beginPath();
          ctx.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
          ctx.fillStyle = shape.fill;
          ctx.fill();
        }
        if (shape.stroke) {
          const circle = Math.abs(shape.w - shape.h) < 0.5 && !shape.stroke.dash;
          const inset = circle ? Math.max(shape.stroke.width * z, MIN_STROKE) / 2 : 0;
          ctx.beginPath();
          ctx.ellipse(cx, cy, Math.max(rx - inset, 0), Math.max(ry - inset, 0), 0, 0, Math.PI * 2);
          stroke(ctx, shape.stroke, z);
        }
        break;
      }
      case 'path': {
        const points = shape.points;
        if (points.length < 4) break;
        ctx.beginPath();
        ctx.moveTo(sx(points[0] ?? 0), sy(points[1] ?? 0));
        for (let i = 2; i + 1 < points.length; i += 2) ctx.lineTo(sx(points[i] ?? 0), sy(points[i + 1] ?? 0));
        if (shape.closed) ctx.closePath();
        if (shape.fill) {
          ctx.fillStyle = shape.fill;
          ctx.fill();
        }
        if (shape.stroke) stroke(ctx, shape.stroke, z);
        break;
      }
      case 'text':
        text(ctx, shape, view);
        break;
      case 'bar': {
        const h = shape.h * z;
        ctx.beginPath();
        ctx.roundRect(sx(shape.x), sy(shape.y), shape.w * z, h, h / 2);
        ctx.fillStyle = shape.color;
        ctx.fill();
        break;
      }
      case 'image': {
        const image = images.get(shape.src);
        if (!image) break;
        const [fx, fy, fw, fh] = shape.frame;
        ctx.save();
        ctx.beginPath();
        ctx.roundRect(sx(fx), sy(fy), fw * z, fh * z, shape.radius * z);
        ctx.clip();
        ctx.drawImage(image, sx(shape.x), sy(shape.y), shape.w * z, shape.h * z);
        ctx.restore();
        break;
      }
      case 'clip':
        clips += 1;
        ctx.save();
        ctx.beginPath();
        ctx.rect(sx(shape.x), sy(shape.y), shape.w * z, shape.h * z);
        ctx.clip();
        break;
      case 'unclip':
        if (clips > 0) {
          clips -= 1;
          ctx.restore();
        }
        break;
    }
  }
  for (; clips > 0; clips -= 1) ctx.restore();
}
