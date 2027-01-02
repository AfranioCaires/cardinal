import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import { paperIcons } from './icons';
import { SEGMENT, SEGMENTS } from './PaperSide';
import { Writer } from './writer';

// The layers of a document's links (crates/cardinal/src/paper/links.rs): the choice of a target for the selected
// words, the card of a link that leads nowhere, and the way back from a followed one.

/** Where a layer opens, in pixels of the window. */
export interface Anchor {
  x: number;
  y: number;
}

/** The surface of a menu (insert.rs `menu_panel`), kept inside the window and closed by a press outside it. */
function Layer({ at, width, onClose, children }: { at: Anchor; width: number; onClose: () => void; children: ReactNode }) {
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const away = (event: PointerEvent) => {
      if (!panel.current?.contains(event.target as Node)) onClose();
    };
    window.addEventListener('pointerdown', away, true);
    return () => window.removeEventListener('pointerdown', away, true);
  });
  const left = Math.max(Math.min(at.x, window.innerWidth - width - 8), 8);
  return (
    <div
      ref={panel}
      className="fixed z-50 flex flex-col rounded-[12px] bg-[var(--raised)] p-1 text-[12.5px] text-foreground shadow-[var(--float-shadow),inset_0_0_0_1px_var(--hairline)]"
      style={{ left, top: at.y, width }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.stopPropagation();
          onClose();
        }
      }}
    >
      {children}
    </div>
  );
}

/** The choice of a link's target: figures, sections or documents, searched by name (links.rs `render_link_picker`). */
export function LinkPicker({ writer, at, onDone, onClose }: { writer: Writer; at: Anchor; onDone: () => void; onClose: () => void }) {
  const [tab, setTab] = useState(0);
  const [query, setQuery] = useState('');
  const labels = Writer.tab_labels();
  const options: [string, string, string, string | null][] = JSON.parse(writer.link_options(tab, query));
  const apply = (target: string) => {
    if (writer.apply_link(target)) onDone();
    else onClose();
  };
  return (
    <Layer at={at} width={420} onClose={onClose}>
      <ToggleGroup type="single" className={cn(SEGMENTS, 'mb-1 self-start')} value={String(tab)} onValueChange={(value) => value && setTab(Number(value))}>
        {labels.map((label, i) => (
          <ToggleGroupItem key={label} value={String(i)} className={SEGMENT}>
            {label}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <label className="mb-1 flex h-7 items-center gap-1 rounded-md border border-input bg-background px-2 focus-within:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]">
        <Icon svg={paperIcons.search} size={14} className="flex-none text-muted-foreground" />
        <input
          autoFocus
          aria-label={tr('paper.link.search')}
          placeholder={tr('paper.link.search')}
          value={query}
          className="h-full min-w-0 flex-1 bg-transparent outline-none placeholder:text-faint"
          onChange={(event) => setQuery(event.currentTarget.value)}
          onKeyDown={(event) => {
            const first = options[0];
            if (event.key === 'Enter' && first) apply(first[0]);
          }}
        />
      </label>
      {options.length === 0 && <div className="p-2 text-muted-foreground">{tr('paper.link.none')}</div>}
      {options.map(([target, name, hint, tag], index) => (
        <div key={target} className="flex items-center gap-1">
          {tag && <span className="flex h-[18px] flex-none items-center rounded-[4px] bg-[var(--recessed)] px-1 font-mono text-[11px] leading-[14px] text-muted-foreground">{tag}</span>}
          <button
            aria-label={name}
            className={cn(
              'flex h-7 min-w-0 flex-1 items-center gap-1 rounded-[7px] px-2 text-left whitespace-nowrap outline-none transition-colors duration-[120ms] hover:bg-[var(--hover)]',
              index === 0 && 'bg-[var(--selected)] hover:bg-[var(--selected)]',
            )}
            onClick={() => apply(target)}
          >
            <Icon svg={paperIcons.link} size={15} className="flex-none text-muted-foreground" />
            <span className="min-w-0 flex-1 truncate">{name}</span>
            <span className="flex-none text-[11.5px] leading-4 text-muted-foreground">{hint}</span>
          </button>
        </div>
      ))}
    </Layer>
  );
}

/** The card of a link that leads nowhere, with its fixes (links.rs `render_broken_card`). */
export function BrokenCard({ target, at, onRetarget, onRemove, onClose }: { target: string; at: Anchor; onRetarget: () => void; onRemove: () => void; onClose: () => void }) {
  const button = 'flex h-7 items-center gap-1 rounded-md border border-input bg-[var(--raised)] px-2 font-medium transition-colors duration-[120ms] hover:bg-[var(--hover)]';
  return (
    <Layer at={at} width={300} onClose={onClose}>
      <div className="flex flex-col gap-1 p-2">
        <div className="flex items-center gap-1 font-semibold">
          <Icon svg={paperIcons.triangleAlert} size={16} className="text-[var(--danger)]" />
          {tr('paper.link.broken_title')}
        </div>
        <div className="break-all text-muted-foreground">{target}</div>
        <div className="mt-2 flex gap-2">
          <button className={button} onClick={onRetarget}>
            <Icon svg={paperIcons.link} size={15} />
            {tr('paper.link.retarget')}
          </button>
          <button className={button} onClick={onRemove}>
            <Icon svg={paperIcons.unlink} size={15} />
            {tr('paper.link.remove')}
          </button>
        </div>
      </div>
    </Layer>
  );
}
