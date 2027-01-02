import { useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { catalog } from '../core';
import { Sketch } from '../shell/Sketch';
import { tr } from '../i18n';
import type { Editor } from '../board/editor';
import { FitIcon as Icon } from './FitIcon';
import { DANGER, QUIET } from './Inspector';
import { deskIcons } from './icons';

// The desktop's project panel (crates/cardinal/src/shell/project_panel.rs): the diagrams of the open file with their
// views, then its documents and presentations. It floats over the canvas beside the rail, or pinned it is a column
// that pushes the canvas.

/** How the panel shows, as the settings store it. */
export type ProjectMode = 'closed' | 'open' | 'pinned';

export const PROJECT_W = 264;
const MIN_W = 200;
const MAX_W = 420;

interface Row {
  row: 'section' | 'item' | 'view';
  id: string;
  view: string;
  label: string;
  kind: string;
  changed: boolean;
  open: boolean;
}

const ICON_BUTTON =
  'grid size-7 flex-none place-items-center rounded-md text-foreground transition-colors duration-[120ms] hover:bg-accent aria-pressed:bg-[var(--selected)]';
const MENU_HEADING = 'flex h-7 items-center px-2 text-[11.5px] leading-4 text-muted-foreground';
const MENU_RULE = 'my-1 h-px flex-none bg-[var(--hairline)]';

function IconButton({ label, icon, pressed, onClick }: { label: string; icon: string; pressed?: boolean; onClick?: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button aria-label={label} aria-pressed={pressed} className={ICON_BUTTON} onClick={onClick}>
          <Icon svg={icon} size={17} />
        </button>
      </TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  );
}

/**
 * The panel's content and frame. `onItem` opens a document or a presentation, which the board does not show;
 * `onChange` follows every change the panel made to the board.
 */
export function ProjectPanel({
  editor,
  mode,
  width,
  left,
  changes,
  onMode,
  onWidth,
  onItem,
  onChange,
}: {
  editor: Editor;
  mode: Exclude<ProjectMode, 'closed'>;
  width: number;
  /** Where the panel's left edge is in the canvas area: right of the rail. */
  left: number;
  changes: number;
  onMode: (mode: ProjectMode) => void;
  onWidth: (width: number, done: boolean) => void;
  onItem: (id: string, kind: string) => void;
  onChange: () => void;
}) {
  const rows: Row[] = useMemo(() => JSON.parse(editor.project_rows()), [editor, changes]);
  const known = useMemo(() => catalog(), []);
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const [renaming, setRenaming] = useState<string | null>(null);
  const [removal, setRemoval] = useState<{ id: string; title: string; detail: string } | null>(null);
  const frame = useRef<HTMLDivElement>(null);
  const shown = rows.find((row) => row.row === 'item' && row.open)?.id;

  // The item shown opens in the tree, as the desktop expands the row of the item it opens.
  useEffect(() => {
    if (shown) setExpanded((keys) => (keys.has(shown) ? keys : new Set(keys).add(shown)));
  }, [shown]);

  // Floating over the canvas, a click outside or Escape closes it; not while a menu or a dialog it opened shows.
  useEffect(() => {
    if (mode !== 'open') return;
    const outside = (event: PointerEvent) => {
      if (renaming || removal) return;
      const target = event.target;
      if (!(target instanceof Node) || frame.current?.contains(target)) return;
      if (target instanceof Element && target.closest('[data-radix-popper-content-wrapper],[role=dialog],[aria-label="' + tr('shell.project.title') + '"]')) return;
      onMode('closed');
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !renaming && !removal) onMode('closed');
    };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('keydown', escape);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('keydown', escape);
    };
  }, [mode, renaming, removal]);

  function toggle(id: string) {
    setExpanded((keys) => {
      const next = new Set(keys);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }

  function open(row: Row) {
    if (!editor.open_model(row.id, row.view)) onItem(row.id, row.kind);
    onChange();
    if (mode === 'open') onMode('closed');
  }

  function added(id: string | undefined) {
    if (id === undefined) return;
    onChange();
    const row = (JSON.parse(editor.project_rows()) as Row[]).find((entry) => entry.row === 'item' && entry.id === id);
    if (row && (row.kind === 'paper' || row.kind === 'presentation')) onItem(id, row.kind);
  }

  function rename(id: string, name: string) {
    setRenaming(null);
    if (editor.rename_item(id, name)) onChange();
  }

  function askRemoval(id: string) {
    const asked: { title: string; detail: string } | null = JSON.parse(editor.removal(id));
    if (asked) setRemoval({ id, ...asked });
    else onChange();
  }

  function resize(event: ReactPointerEvent<HTMLDivElement>) {
    event.preventDefault();
    const handle = event.currentTarget;
    handle.setPointerCapture(event.pointerId);
    const origin = frame.current?.getBoundingClientRect().left ?? 0;
    const move = (moved: PointerEvent) => onWidth(Math.min(MAX_W, Math.max(MIN_W, moved.clientX - origin)), false);
    const up = (ended: PointerEvent) => {
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', up);
      onWidth(Math.min(MAX_W, Math.max(MIN_W, ended.clientX - origin)), true);
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', up);
  }

  let parentOpen = true;
  const tree = rows.map((row, i) => {
    if (row.row === 'section') {
      parentOpen = true;
      return (
        <div key={`s${i}`} className="flex h-7 flex-none items-end pb-[7px] pl-2 text-[12.5px] leading-4 font-medium text-muted-foreground">
          {row.label}
        </div>
      );
    }
    if (row.row === 'view') {
      if (!parentOpen) return null;
      return (
        <button
          key={`${row.id}#${row.view}`}
          aria-current={row.open || undefined}
          className="flex h-7 w-full flex-none items-center gap-1 rounded-[7px] pr-2 pl-[42px] text-left text-[12.5px] leading-4 font-medium text-foreground transition-colors duration-[120ms] hover:bg-accent aria-[current]:bg-[var(--selected)]"
          onClick={() => open(row)}
        >
          <Icon svg={deskIcons.scanEye} size={12} className="text-faint" />
          <span className="min-w-0 flex-1 truncate">{row.label}</span>
        </button>
      );
    }
    const folder = rows[i + 1]?.row === 'view';
    const isOpen = expanded.has(row.id);
    parentOpen = isOpen;
    const selected = row.open && !rows.some((other) => other.row === 'view' && other.id === row.id && other.open);
    return (
      <div
        key={row.id}
        role="button"
        tabIndex={0}
        aria-current={selected || undefined}
        aria-expanded={folder ? isOpen : undefined}
        className="group flex h-7 w-full flex-none cursor-default items-center gap-1 rounded-[7px] pt-[2px] pr-1 pl-2 text-[12.5px] leading-4 font-medium transition-colors duration-[120ms] outline-none hover:bg-accent focus-visible:shadow-[inset_0_0_0_1px_var(--accent)] aria-[current]:bg-[var(--selected)]"
        onClick={(event) => {
          if (renaming === row.id) return;
          if (event.detail >= 2) setRenaming(row.id);
          else if (folder && (event.target as Element).closest('[data-chevron]')) toggle(row.id);
          else open(row);
        }}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && renaming !== row.id) open(row);
          if (event.key === 'F2') setRenaming(row.id);
        }}
      >
        <span data-chevron className="grid w-[14px] flex-none place-items-center text-faint">
          {folder && <Icon svg={isOpen ? deskIcons.down : deskIcons.chevronRight} size={12} />}
        </span>
        <span className={cn('w-[30px] flex-none truncate font-mono text-[11px] leading-[14px] font-normal uppercase', row.open ? 'text-foreground' : 'text-faint')}>
          {tr(`shell.chip.${row.kind}`)}
        </span>
        {renaming === row.id ? (
          <input
            autoFocus
            defaultValue={row.label}
            aria-label={tr('shell.project.rename')}
            className="h-6 min-w-0 flex-1 rounded-md border border-input bg-background px-1.5 text-[12.5px] leading-4 text-foreground outline-none focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]"
            onFocus={(event) => event.currentTarget.select()}
            onClick={(event) => event.stopPropagation()}
            onBlur={(event) => rename(row.id, event.currentTarget.value)}
            onKeyDown={(event) => {
              event.stopPropagation();
              if (event.key === 'Enter') event.currentTarget.blur();
              if (event.key === 'Escape') setRenaming(null);
            }}
          />
        ) : (
          <span className="min-w-0 flex-1 truncate text-foreground">{row.label}</span>
        )}
        {row.changed && <span className="size-1.5 flex-none rounded-[4px] bg-muted-foreground" />}
        <DropdownMenu modal={false}>
          <Tooltip>
            <TooltipTrigger asChild>
              <DropdownMenuTrigger asChild>
                <button
                  aria-label={tr('shell.project.more')}
                  className={cn(ICON_BUTTON, 'invisible group-hover:visible data-[state=open]:visible')}
                  onClick={(event) => event.stopPropagation()}
                >
                  <Icon svg={deskIcons.more} size={15} />
                </button>
              </DropdownMenuTrigger>
            </TooltipTrigger>
            <TooltipContent side="bottom">{tr('shell.project.more')}</TooltipContent>
          </Tooltip>
          <DropdownMenuContent desk align="start" onClick={(event) => event.stopPropagation()}>
            <DropdownMenuItem desk onSelect={() => setTimeout(() => setRenaming(row.id))}>
              {tr('shell.project.rename')}
            </DropdownMenuItem>
            <DropdownMenuItem desk onSelect={() => added(editor.duplicate_item(row.id))}>
              {tr('shell.project.duplicate')}
            </DropdownMenuItem>
            <div role="separator" className={MENU_RULE} />
            <DropdownMenuItem desk onSelect={() => askRemoval(row.id)}>
              {tr('shell.remove')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    );
  });

  return (
    <div
      ref={frame}
      aria-label={tr('shell.project.title')}
      className={cn(
        'z-20 flex flex-none flex-col bg-[var(--panel)]',
        mode === 'open'
          ? 'absolute top-3 bottom-3 rounded-[12px] border border-[var(--hairline)] shadow-[var(--float-shadow)]'
          : 'relative h-full border-r border-border',
      )}
      style={{ width, left: mode === 'open' ? left + 12 : undefined }}
    >
      <div className="flex h-10 flex-none items-center gap-1 border-b border-[var(--hairline)] pr-1.5 pb-0.5 pl-3">
        <span className="flex-1 text-[13px] leading-5 font-medium">{tr('shell.project.title')}</span>
        <DropdownMenu modal={false}>
          <Tooltip>
            <TooltipTrigger asChild>
              <DropdownMenuTrigger asChild>
                <button aria-label={tr('shell.project.add')} className={ICON_BUTTON}>
                  <Icon svg={deskIcons.plus} size={17} />
                </button>
              </DropdownMenuTrigger>
            </TooltipTrigger>
            <TooltipContent side="bottom">{tr('shell.project.add')}</TooltipContent>
          </Tooltip>
          <DropdownMenuContent desk align="start">
            {known.categories
              .filter((category) => known.kinds.some((kind) => kind.category === category.id))
              .map((category, i) => (
                <div key={category.id} role="group" aria-label={category.label} className="flex flex-col">
                  {i > 0 && <div role="separator" className={MENU_RULE} />}
                  <div className={MENU_HEADING}>{category.label}</div>
                  {known.kinds
                    .filter((kind) => kind.category === category.id)
                    .map((kind) => (
                      <DropdownMenuItem desk key={kind.id} onSelect={() => added(editor.add_item(kind.id))}>
                        <span className="text-muted-foreground">
                          <Sketch sketch={kind.sketch} width={28} height={18} paper="var(--popover)" />
                        </span>
                        {kind.label}
                      </DropdownMenuItem>
                    ))}
                </div>
              ))}
            <div role="separator" className={MENU_RULE} />
            <DropdownMenuItem desk onSelect={() => added(editor.add_item('paper'))}>
              {tr('shell.items.new_document')}
            </DropdownMenuItem>
            <DropdownMenuItem desk onSelect={() => added(editor.add_item('presentation'))}>
              {tr('shell.items.new_presentation')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <IconButton
          label={tr(mode === 'pinned' ? 'shell.project.unpin' : 'shell.project.pin')}
          icon={deskIcons.pin}
          pressed={mode === 'pinned'}
          onClick={() => onMode(mode === 'pinned' ? 'open' : 'pinned')}
        />
      </div>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-1 pt-1 [scrollbar-width:thin]">{tree}</div>
      <div className="absolute top-0 -right-1 bottom-0 w-2 cursor-col-resize" onPointerDown={resize} />
      <Dialog open={removal !== null} onOpenChange={(shown) => !shown && setRemoval(null)}>
        <DialogContent className="w-[400px] gap-2 p-5">
          <DialogTitle>{removal?.title}</DialogTitle>
          <DialogDescription>{removal?.detail}</DialogDescription>
          <div className="flex justify-end gap-2 pt-3">
            <button className={QUIET} onClick={() => setRemoval(null)}>
              {tr('shell.cancel')}
            </button>
            <button
              className={DANGER}
              onClick={() => {
                if (removal && editor.remove_item(removal.id)) onChange();
                setRemoval(null);
              }}
            >
              {tr('shell.remove')}
            </button>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
