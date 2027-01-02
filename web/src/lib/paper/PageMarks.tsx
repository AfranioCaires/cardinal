import type { PointerEvent as ReactPointerEvent } from 'react';
import { Icon } from '@/components/icon';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import { itemIcons, paperIcons } from './icons';
import type { WriterState } from './writer';

// What the desktop draws over a page while writing (crates/cardinal/src/paper.rs `render_pages`): the selection's
// wash, the caret in the ink of the paper's look, the ring of a selected block with its side handles on a diagram,
// and the "/" menu under the caret.

/** The room between a selected block and its ring, in pixels. */
const RING_OUT = 6;
const TITLES = ['paper.insert.group_project', 'paper.insert.group_text', 'paper.insert.group_page'];

export function PageMarks({
  page,
  scale,
  state,
  focused,
  onSlash,
  onHandle,
}: {
  page: number;
  /** Pixels per point. */
  scale: number;
  state: WriterState;
  /** Whether the page has the keys; an unfocused selection is washed grey. */
  focused: boolean;
  onSlash: (index: number) => void;
  /** A press on a side handle of the selected diagram, which drags its width. */
  onHandle?: (event: ReactPointerEvent) => void;
}) {
  const caret = state.caret?.page === page ? state.caret : null;
  const block = state.block?.page === page ? state.block : null;
  let previous = -1;
  return (
    <>
      {state.selection
        .filter((rect) => rect.page === page)
        .map((rect, i) => (
          <span
            key={i}
            aria-hidden
            className={cn('pointer-events-none absolute', focused ? 'bg-[var(--accent)] opacity-30' : 'bg-[rgb(128_128_128)] opacity-[0.24]')}
            style={{ left: rect.x * scale, top: rect.y * scale, width: Math.max(rect.w, 0.5) * scale, height: rect.h * scale }}
          />
        ))}
      {caret && focused && (
        <span
          key={`${caret.x}:${caret.y}:${state.words}`}
          aria-hidden
          className="paper-caret pointer-events-none absolute w-[1.5px]"
          style={{ left: caret.x * scale - 0.75, top: caret.y * scale, height: caret.h * scale, background: state.ink ?? 'var(--text)' }}
        />
      )}
      {block && (
        <>
          <span
            aria-hidden
            className="pointer-events-none absolute rounded-[4px] border-2 border-[var(--accent)]"
            style={{ left: block.x * scale - RING_OUT, top: block.y * scale - RING_OUT, width: block.w * scale + 2 * RING_OUT, height: block.h * scale + 2 * RING_OUT }}
          />
          {state.diagram &&
            [block.x * scale - RING_OUT - 4, block.x * scale + block.w * scale + RING_OUT - 4].map((left) => (
              <span
                key={left}
                aria-hidden
                className="absolute size-2 cursor-ew-resize rounded-[4px] border-2 border-[var(--accent)] bg-white before:absolute before:-inset-2 before:content-['']"
                style={{ left, top: block.y * scale - RING_OUT + (block.h * scale + 2 * RING_OUT) / 2 - 4 }}
                onPointerDown={(event) => {
                  if (event.button !== 0 || !onHandle) return;
                  event.preventDefault();
                  event.stopPropagation();
                  onHandle(event);
                }}
              />
            ))}
        </>
      )}
      {caret && state.slash && state.slash.items.length > 0 && (
        <div
          role="listbox"
          className="absolute z-10 flex w-[240px] flex-col rounded-[12px] bg-[var(--raised)] p-1 font-ui text-foreground shadow-[var(--float-shadow),inset_0_0_0_1px_var(--hairline)]"
          style={{ left: caret.x * scale, top: (caret.y + caret.h) * scale + 6 }}
          onPointerDown={(event) => {
            event.preventDefault();
            event.stopPropagation();
          }}
        >
          {state.slash.items.map((item, i) => {
            const title = item.group !== previous ? TITLES[item.group] : undefined;
            previous = item.group;
            const on = i === state.slash?.index;
            return (
              <div key={item.label} className="flex flex-col">
                {title && <div className="px-2 pt-2 pb-1 font-mono text-[11px] leading-[14px] text-muted-foreground">{tr(title)}</div>}
                <button
                  role="option"
                  aria-selected={on}
                  tabIndex={-1}
                  className={cn('flex h-7 w-full items-center gap-1 rounded-[7px] px-2 text-left text-[12.5px] leading-4 transition-colors duration-[120ms] hover:bg-[var(--hover)]', on && 'bg-[var(--selected)] hover:bg-[var(--selected)]')}
                  onClick={() => onSlash(i)}
                >
                  <Icon svg={itemIcons[item.icon] ?? paperIcons.network} size={15} className="text-muted-foreground" />
                  <span className="min-w-0 flex-1 truncate">{item.label}</span>
                  {on && (
                    <kbd className="flex h-[18px] items-center rounded-[4px] bg-[var(--recessed)] px-1 font-mono text-[11px] leading-[14px] text-muted-foreground">
                      Enter
                    </kbd>
                  )}
                </button>
              </div>
            );
          })}
        </div>
      )}
    </>
  );
}
