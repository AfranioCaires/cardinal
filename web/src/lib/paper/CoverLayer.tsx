import { useLayoutEffect, useRef, useState } from 'react';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { Icon } from '@/components/icon';
import { cn } from '@/lib/utils';
import { paperIcons } from './icons';
import type { CoverText, Covers, Ghost, GhostPiece } from './writer';

// The cover's texts changed where the page draws them (crates/cardinal/src/paper/cover.rs): a click on the title, the
// code, the version, the date or the figure opens a box over it, a click on the status opens its choices there, and
// the places of the texts the paper leaves empty show in grey while the pointer is on the page.

/** Room around a cover text that still takes its click, in pixels (cover.rs `PAD`). */
const PAD = 4;
/** The narrowest box a cover text is typed in (cover.rs `EDITOR_MIN_W`). */
const EDITOR_MIN_W = 160;
/** The smallest type a cover text is typed in, in points (cover.rs `MIN_SIZE`). */
const MIN_SIZE = 9;
/** Line height of the typed text, as a fraction of its size (cover.rs `LEADING`). */
const LEADING = 1.2;

/** The cover text being typed over: which one, and whether it is the place of an empty one. */
export interface CoverEdit {
  key: string;
  empty: boolean;
  /** Where the click that opened the box was, in client pixels: the caret goes under it. */
  at?: [number, number];
}

/** The inner room of the box the text is typed in, as the desktop's borderless textarea keeps it, in pixels. */
const FIELD_PAD_X = 12;
const FIELD_PAD_Y = 8;

/** The offset in `area`'s text of the character nearest client point (`x`, `y`), measured on a copy of its lines. */
function offsetAt(area: HTMLTextAreaElement, x: number, y: number): number {
  const style = getComputedStyle(area);
  const rect = area.getBoundingClientRect();
  const copy = document.createElement('div');
  for (const name of ['font', 'letterSpacing', 'lineHeight', 'padding', 'border', 'boxSizing', 'wordSpacing', 'tabSize'] as const) copy.style[name] = style[name];
  Object.assign(copy.style, { position: 'fixed', left: `${rect.left}px`, top: `${rect.top}px`, width: `${rect.width}px`, whiteSpace: 'pre-wrap', overflowWrap: 'break-word', visibility: 'hidden' });
  const text = area.value;
  for (const letter of text) copy.append(Object.assign(document.createElement('span'), { textContent: letter }));
  document.body.append(copy);
  let best = text.length;
  let distance = Infinity;
  let offset = 0;
  for (const span of Array.from(copy.children)) {
    const box = span.getBoundingClientRect();
    const across = x < box.left + box.width / 2 ? 0 : 1;
    const away = Math.max(box.top - y, y - box.bottom, 0) * 1000 + Math.abs(x - (across ? box.right : box.left));
    if (away < distance) {
      distance = away;
      best = offset + across * (span.textContent?.length ?? 1);
    }
    offset += span.textContent?.length ?? 1;
  }
  copy.remove();
  return best;
}

/** The box a cover text is typed in, over the text and in its size, reaching the right edge of the text column so it
 * wraps where the page would (cover.rs `render_cover_editor`). */
function CoverEditor({
  field,
  right,
  pageW,
  scale,
  value,
  at,
  onDone,
  onCancel,
}: {
  field: CoverText;
  at?: [number, number];
  right: number;
  pageW: number;
  scale: number;
  value: string;
  onDone: (typed: string) => void;
  onCancel: () => void;
}) {
  const box = useRef<HTMLTextAreaElement>(null);
  const [typed, setTyped] = useState(value);
  const finished = useRef(false);
  const w = Math.max(Math.max(field.w, right - field.x) * scale + 2 * PAD, EDITOR_MIN_W);
  const edge = Math.min(Math.max(right, field.x + field.w) * scale + PAD, pageW * scale);
  const left = Math.max(Math.min(field.x * scale - PAD, edge - w), 0);
  const size = Math.max(field.size, MIN_SIZE) * scale;
  useLayoutEffect(() => {
    const area = box.current;
    if (!area) return;
    area.style.height = '0px';
    area.style.height = `${area.scrollHeight}px`;
  });
  useLayoutEffect(() => {
    const area = box.current;
    if (!area) return;
    area.focus({ preventScroll: true });
    // A click puts the caret under the pointer; the keyboard selects the whole text.
    if (at) {
      const offset = offsetAt(area, ...at);
      area.setSelectionRange(offset, offset);
    } else area.select();
  }, []);
  const finish = (keep: boolean) => {
    if (finished.current) return;
    finished.current = true;
    if (keep) onDone(typed);
    else onCancel();
  };
  return (
    <div
      className={cn(
        'absolute z-10 flex items-center rounded-[4px] border border-[var(--accent)] bg-white text-foreground dark:bg-[var(--panel)]',
        field.strong && 'font-semibold',
      )}
      style={{ left, top: field.y * scale - PAD, width: w, minHeight: field.h * scale + 2 * PAD, paddingInline: PAD }}
      onPointerDown={(event) => event.stopPropagation()}
    >
      <textarea
        ref={box}
        aria-label={field.label}
        rows={1}
        spellCheck={false}
        className="block w-full resize-none overflow-hidden border-0 bg-transparent p-0 font-[inherit] text-inherit outline-none"
        style={{ fontSize: size, lineHeight: `${size * LEADING}px`, padding: `${FIELD_PAD_Y}px ${FIELD_PAD_X}px` }}
        value={typed}
        onChange={(event) => setTyped(event.currentTarget.value)}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === 'Escape') {
            event.preventDefault();
            finish(false);
          } else if (event.key === 'Enter' && !event.shiftKey) {
            event.preventDefault();
            finish(true);
          }
        }}
        onBlur={() => finish(true)}
      />
    </div>
  );
}

/** A piece of an empty text's place, drawn in the place's own colour with its corner at `origin` points. */
function GhostPart({ piece, origin, scale }: { piece: GhostPiece; origin: [number, number]; scale: number }) {
  const place = { left: (piece.x - origin[0]) * scale, top: (piece.y - origin[1]) * scale, width: piece.w * scale, height: piece.h * scale };
  if (piece.shape === 'frame') {
    // A line finer than a device pixel is drawn one pixel wide and faded, as the page's picture thins it.
    const density = window.devicePixelRatio || 1;
    const line = piece.width * scale * density;
    const whole = Math.max(Math.round(line), 1);
    return (
      <span
        aria-hidden
        className="absolute"
        style={{ ...place, border: `${whole / density}px solid ${piece.color}`, borderRadius: piece.radius * scale, opacity: Math.min(line / whole, 1) }}
      />
    );
  }
  // The text stands on the bottom edge of its place, its baseline there as on the page.
  return (
    <svg aria-hidden className="absolute overflow-visible" style={place}>
      <text
        x={0}
        y={piece.h * scale}
        fill="currentColor"
        style={{ fontFamily: `'${piece.family}'`, fontWeight: piece.weight, fontSize: piece.size * scale, letterSpacing: piece.tracking * scale }}
      >
        {piece.text}
      </text>
    </svg>
  );
}

export function CoverLayer({
  page,
  pageW,
  scale,
  covers,
  hovered,
  editing,
  valueOf,
  onEdit,
  onDone,
  onStatus,
}: {
  page: number;
  pageW: number;
  /** Pixels per point. */
  scale: number;
  covers: Covers;
  /** Whether the pointer is on the page, which shows the places of the empty texts. */
  hovered: boolean;
  editing: CoverEdit | null;
  /** What cover text `key` shows now, for the box over it. */
  valueOf: (key: string) => string;
  onEdit: (edit: CoverEdit | null) => void;
  onDone: (key: string, typed: string) => void;
  onStatus: (index: number) => void;
}) {
  const right = covers.right[page] ?? pageW;
  const texts = covers.texts.filter((text) => text.page === page);
  const ghosts = covers.ghosts.filter((ghost) => ghost.page === page);
  const editor = (field: CoverText, value: string) => (
    <CoverEditor
      key={`${field.key}-edit`}
      field={field}
      right={right}
      pageW={pageW}
      scale={scale}
      value={value}
      at={editing?.at}
      onDone={(typed) => {
        onEdit(null);
        onDone(field.key, typed);
      }}
      onCancel={() => onEdit(null)}
    />
  );
  const place = (ghost: Ghost) => {
    const typing = editing?.empty && editing.key === ghost.key;
    const origin: [number, number] = [ghost.x - PAD / scale, ghost.y - PAD / scale];
    return (
      <div key={`ghost-${ghost.key}`} className="contents">
        <button
          aria-label={ghost.label}
          className="group absolute rounded-[4px] outline-none transition-opacity duration-[120ms] focus-visible:opacity-100"
          style={{
            left: origin[0] * scale,
            top: origin[1] * scale,
            width: ghost.w * scale + 2 * PAD,
            height: ghost.h * scale + 2 * PAD,
            opacity: typing || hovered ? 1 : 0,
            color: ghost.rest,
            ['--over' as string]: ghost.over,
          }}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={(event) => onEdit({ key: ghost.key, empty: true, at: event.detail > 0 ? [event.clientX, event.clientY] : undefined })}
        >
          <span className="absolute inset-0 transition-colors duration-[120ms] group-hover:text-[var(--over)]">
            {ghost.pieces
              .filter((piece) => !(typing && piece.shape === 'text' && piece.value))
              .map((piece, i) => (
                <GhostPart key={i} piece={piece} origin={origin} scale={scale} />
              ))}
          </span>
        </button>
        {typing && editor(ghost.place, '')}
      </div>
    );
  };
  return (
    <>
      {ghosts.map(place)}
      {texts.map((field) => {
        if (editing && !editing.empty && editing.key === field.key) return editor(field, valueOf(field.key));
        const box = { left: field.from * scale - PAD, top: field.y * scale - PAD, width: (field.to - field.from) * scale + 2 * PAD, height: field.h * scale + 2 * PAD };
        const look = 'absolute rounded-[4px] outline-none focus-visible:shadow-[0_0_0_2px_var(--accent)]';
        if (field.key === 'status')
          return (
            <DropdownMenu key={field.key} modal={false}>
              <DropdownMenuTrigger asChild>
                <button aria-label={field.label} className={look} style={box} onPointerDown={(event) => event.stopPropagation()} />
              </DropdownMenuTrigger>
              <DropdownMenuContent desk align="start" sideOffset={2}>
                {covers.statuses.map((name, index) => (
                  <DropdownMenuItem desk key={name} onSelect={() => onStatus(index)}>
                    <span className="flex-1">{name}</span>
                    {covers.status === index && <Icon svg={paperIcons.check} size={14} />}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuContent>
            </DropdownMenu>
          );
        return (
          <button
            key={field.key}
            aria-label={field.label}
            className={cn(look, 'cursor-text')}
            style={box}
            onPointerDown={(event) => event.stopPropagation()}
            onClick={(event) => onEdit({ key: field.key, empty: false, at: event.detail > 0 ? [event.clientX, event.clientY] : undefined })}
          />
        );
      })}
    </>
  );
}
