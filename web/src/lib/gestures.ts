/** What a view does with the pointer: move by a distance, or zoom by a factor about a point, in CSS pixels. */
export interface Handlers {
  pan(dx: number, dy: number): void;
  zoom(factor: number, x: number, y: number): void;
}

/** Pixels one wheel line scrolls, for devices that report lines. */
const LINE_PX = 16;
/** How much one wheel pixel zooms with Ctrl held or on a trackpad pinch. */
const WHEEL_ZOOM = 0.01;

/**
 * Pans and zooms `element` with the wheel (Ctrl or a trackpad pinch zooms at the pointer), a one-finger or mouse drag,
 * and a two-finger pinch. `drag` says which pointers pan by dragging. Returns what detaches the listeners.
 */
export function attach(
  element: HTMLElement,
  handlers: Handlers,
  drag: (pointerType: string) => boolean = () => true,
): () => void {
  const pointers = new Map<number, { x: number; y: number }>();
  let pinch: { distance: number; x: number; y: number } | null = null;

  const local = (event: { clientX: number; clientY: number }) => {
    const box = element.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  };

  const twoFingers = () => {
    const [a, b] = [...pointers.values()];
    if (!a || !b) return null;
    return { distance: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  };

  const onWheel = (event: WheelEvent) => {
    event.preventDefault();
    const scale = event.deltaMode === 1 ? LINE_PX : 1;
    const at = local(event);
    if (event.ctrlKey || event.metaKey) {
      handlers.zoom(Math.exp(-event.deltaY * scale * WHEEL_ZOOM), at.x, at.y);
    } else {
      const [dx, dy] = event.shiftKey && !event.deltaX ? [event.deltaY, 0] : [event.deltaX, event.deltaY];
      handlers.pan(-dx * scale, -dy * scale);
    }
  };

  const onDown = (event: PointerEvent) => {
    if (event.pointerType === 'mouse' && event.button !== 0) return;
    if (!drag(event.pointerType) && event.pointerType !== 'touch') return;
    element.setPointerCapture(event.pointerId);
    pointers.set(event.pointerId, local(event));
    pinch = twoFingers();
  };

  const onMove = (event: PointerEvent) => {
    const last = pointers.get(event.pointerId);
    if (!last) return;
    const at = local(event);
    pointers.set(event.pointerId, at);
    const now = twoFingers();
    if (now && pinch) {
      handlers.pan(now.x - pinch.x, now.y - pinch.y);
      if (pinch.distance > 0) handlers.zoom(now.distance / pinch.distance, now.x, now.y);
      pinch = now;
    } else if (pointers.size === 1 && drag(event.pointerType)) {
      handlers.pan(at.x - last.x, at.y - last.y);
    }
  };

  const onUp = (event: PointerEvent) => {
    pointers.delete(event.pointerId);
    pinch = twoFingers();
  };

  element.addEventListener('wheel', onWheel, { passive: false });
  element.addEventListener('pointerdown', onDown);
  element.addEventListener('pointermove', onMove);
  element.addEventListener('pointerup', onUp);
  element.addEventListener('pointercancel', onUp);
  return () => {
    element.removeEventListener('wheel', onWheel);
    element.removeEventListener('pointerdown', onDown);
    element.removeEventListener('pointermove', onMove);
    element.removeEventListener('pointerup', onUp);
    element.removeEventListener('pointercancel', onUp);
  };
}
