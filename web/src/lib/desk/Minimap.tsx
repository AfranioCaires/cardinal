import { useRef, type PointerEvent } from 'react';
import type { Minimap as Map } from '../board/editor';

// The desktop's minimap (crates/cardinal/src/canvas/minimap.rs): the whole diagram in a small card at the canvas's
// bottom right, the view drawn over it; a press or a drag moves the view there.

const W = 112;
const H = 72;
const PAD = 6;

export function Minimap({ map, onCenter }: { map: Map; onCenter: (x: number, y: number) => void }) {
  const dragging = useRef(false);
  const [wx, wy, ww, wh] = map.world;
  const scale = Math.min((W - PAD * 2) / Math.max(ww, 1), (H - PAD * 2) / Math.max(wh, 1));
  const left = (W - ww * scale) / 2;
  const top = (H - wh * scale) / 2;
  const place = ([x, y, w, h]: [number, number, number, number]) => ({
    left: left + (x - wx) * scale,
    top: top + (y - wy) * scale,
    width: Math.max(w * scale, 2),
    height: Math.max(h * scale, 2),
  });
  function jump(event: PointerEvent<HTMLDivElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    onCenter(wx + (event.clientX - box.left - left) / scale, wy + (event.clientY - box.top - top) / scale);
  }

  return (
    <div
      aria-hidden="true"
      className="absolute right-3 bottom-3 cursor-pointer overflow-hidden rounded-[var(--radius-row)] border border-[var(--hairline)] bg-[var(--panel)]"
      style={{ width: W, height: H }}
      onPointerDown={(event) => {
        event.stopPropagation();
        event.currentTarget.setPointerCapture(event.pointerId);
        dragging.current = true;
        jump(event);
      }}
      onPointerMove={(event) => dragging.current && jump(event)}
      onPointerUp={() => {
        dragging.current = false;
      }}
    >
      {map.shapes.map((shape, i) => (
        <i key={i} className="absolute rounded-[1px] bg-muted-foreground/55" style={place(shape)} />
      ))}
      <i className="absolute rounded-[4px] border border-muted-foreground bg-foreground/[0.06]" style={place(map.view)} />
    </div>
  );
}
