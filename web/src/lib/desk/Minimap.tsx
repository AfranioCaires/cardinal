import { useRef, type PointerEvent } from 'react';
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuTrigger } from '@/components/ui/context-menu';
import { closeFocus } from '@/components/ui/focus';
import type { Minimap as Map } from '../board/editor';
import { tr } from '../i18n';

// The desktop's minimap (crates/cardinal/src/canvas/minimap.rs): the whole diagram in a small card at the canvas's
// bottom right, the view drawn over it; a press or a drag moves the view there, and its menu hides it.

const W = 112;
const H = 72;
const PAD = 4;
/** The shapes' colour: the muted ink at 55 %, as the desktop paints them. */
const SHAPE = 'color-mix(in srgb, var(--ink-muted) 55%, transparent)';

export function Minimap({ map, onCenter, onHide }: { map: Map; onCenter: (x: number, y: number) => void; onHide: () => void }) {
  const dragging = useRef(false);
  const [wx, wy, ww, wh] = map.world;
  const scale = Math.min((W - PAD * 2) / Math.max(ww, 1), (H - PAD * 2) / Math.max(wh, 1));
  const left = (W - ww * scale) / 2;
  const top = (H - wh * scale) / 2;
  const place = ([x, y, w, h]: [number, number, number, number], least = 0) => ({
    left: left + (x - wx) * scale,
    top: top + (y - wy) * scale,
    width: Math.max(w * scale, least),
    height: Math.max(h * scale, least),
  });
  function jump(event: PointerEvent<HTMLDivElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    onCenter(wx + (event.clientX - box.left - left) / scale, wy + (event.clientY - box.top - top) / scale);
  }

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          aria-hidden="true"
          className="absolute right-3 bottom-3 cursor-pointer overflow-hidden rounded-[var(--radius-row)] border border-[var(--hairline)] bg-[var(--panel)]"
          style={{ width: W, height: H }}
          onPointerDown={(event) => {
            event.stopPropagation();
            if (event.button !== 0) return;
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
            <i key={i} className="absolute rounded-[1px]" style={{ ...place(shape, 2), background: SHAPE }} />
          ))}
          <i className="absolute rounded-[4px] border border-muted-foreground bg-foreground/[0.06]" style={place(map.view)} />
        </div>
      </ContextMenuTrigger>
      <ContextMenuContent collisionPadding={8} onCloseAutoFocus={closeFocus}>
        <ContextMenuItem onSelect={onHide}>{tr('canvas.hide_minimap')}</ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}
