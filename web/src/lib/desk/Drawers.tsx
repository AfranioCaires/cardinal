import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { FitIcon as Icon } from './FitIcon';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import type { Shape } from '../core';
import { Images, paint } from '../painter';
import { tr } from '../i18n';
import type { Editor } from '../board/editor';
import { saveList, storedList } from '../files/store';
import { FIELD, QUIET, STEP } from './Inspector';
import { Confirm } from './SidePanels';
import { deskIcons } from './icons';
import { DRAWINGS, drawn } from './illustration';

// The drawers of the desktop (panels/drawer, panels/icons, panels/library): a 280 px column between the tool rail and
// the canvas, with the saved pieces of diagram or the service icons.

export const DRAWER_W = 280;
export const LIBRARY_KEY = 'cardinal/library.json';
/** How many icons the recent row keeps, as the desktop's settings. */
const RECENT_ICONS = 8;
/** The side of an icon's cell and of its picture, as the desktop's grid. */
const CELL = 46;
const PICTURE = 30;

export type DrawerName = 'library' | 'icons';

interface IconCell {
  id: string;
  label: string;
}

interface IconsSheet {
  chips: { label: string; count: number; on: boolean }[];
  project: IconCell[] | null;
  recent: IconCell[];
  cells: IconCell[];
  none: boolean;
  picking: string | null;
  import: string;
}

interface LibraryRow {
  name: string;
  view: [number, number, number];
  shapes: Shape[];
}

/** The library the page keeps, or an empty one when it cannot be read. */
export function storedLibrary(): unknown[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(LIBRARY_KEY) ?? '[]');
    return Array.isArray(kept) ? kept : [];
  } catch (error) {
    console.warn(error);
    return [];
  }
}

const pictures = new Map<string, string>();

/** The address of icon `id`'s drawing, made once per page. */
function picture(editor: Editor, id: string): string {
  const known = pictures.get(id);
  if (known) return known;
  const svg = editor.icon_svg(id) ?? '';
  const address = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
  pictures.set(id, address);
  return address;
}

export function pushRecentIcon(id: string) {
  const recent = storedList('recent_icons').filter((known) => known !== id);
  saveList('recent_icons', [id, ...recent].slice(0, RECENT_ICONS));
}

function SectionLabel({ text, children }: { text: string; children?: React.ReactNode }) {
  return (
    <div className="flex items-end justify-between pt-3 pb-1">
      <span className="text-[11.5px] leading-4 font-semibold text-muted-foreground">{text}</span>
      {children}
    </div>
  );
}

function IconButton({ tip, icon, onClick }: { tip: string; icon: string; onClick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button className={STEP} aria-label={tip} onClick={onClick}>
          <Icon svg={icon} size={16} />
        </button>
      </TooltipTrigger>
      <TooltipContent>{tip}</TooltipContent>
    </Tooltip>
  );
}

function Cell({ editor, icon, onPick }: { editor: Editor; icon: IconCell; onPick: (id: string) => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          aria-label={icon.label}
          className="grid flex-none place-items-center rounded-[7px] transition-colors duration-[120ms] hover:bg-accent"
          style={{ width: CELL, height: CELL }}
          onClick={() => onPick(icon.id)}
        >
          <img alt="" src={picture(editor, icon.id)} draggable={false} style={{ width: PICTURE, height: PICTURE, objectFit: 'contain' }} />
        </button>
      </TooltipTrigger>
      <TooltipContent>{icon.label}</TooltipContent>
    </Tooltip>
  );
}

function IconsDrawer({
  editor,
  dark,
  changes,
  onPick,
  onCancel,
  onImported,
}: {
  editor: Editor;
  dark: boolean;
  changes: number;
  onPick: (id: string) => void;
  onCancel: () => void;
  onImported: () => void;
}) {
  const files = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [set, setSet] = useState(0);
  const recent = storedList('recent_icons').join(',');
  const sheet: IconsSheet = useMemo(() => JSON.parse(editor.icons(query, set, recent)), [editor, query, set, recent, changes]);
  async function importFiles(input: HTMLInputElement) {
    const picked = Array.from(input.files ?? []);
    input.value = '';
    if (picked.length === 0) return;
    const texts = await Promise.all(picked.map((file) => file.text()));
    editor.import_icons(
      picked.map((file) => file.name),
      texts,
    );
    onImported();
  }

  const row = (cells: IconCell[]) => (
    <div className="flex flex-wrap gap-1">
      {cells.map((icon) => (
        <Cell key={icon.id} editor={editor} icon={icon} onPick={onPick} />
      ))}
    </div>
  );
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-2 p-3">
      <label className={cn(FIELD, 'flex h-7 flex-none items-center gap-1.5')}>
        <Icon svg={deskIcons.search} size={14} className="text-muted-foreground" />
        <input
          className="min-w-0 flex-1 bg-transparent outline-none placeholder:text-faint"
          aria-label={tr('side.icons')}
          value={query}
          onChange={(event) => setQuery(event.currentTarget.value)}
        />
      </label>
      <div className="flex flex-none flex-wrap gap-1">
        {sheet.chips.map((chip, i) => (
          <button
            key={i}
            aria-pressed={chip.on}
            className={cn(
              'h-5 rounded-[4px] px-2 font-mono text-[11px] leading-[14px] transition-colors duration-[120ms]',
              chip.on ? 'bg-[var(--selected)] text-foreground' : 'bg-recessed text-muted-foreground hover:bg-accent',
            )}
            onClick={() => setSet(i)}
          >
            {chip.label} {chip.count}
          </button>
        ))}
      </div>
      {sheet.picking && (
        <div className="flex flex-none items-center gap-1 rounded-[7px] bg-recessed p-2 text-[12.5px] font-medium text-foreground">
          <span className="flex-1">{sheet.picking}</span>
          <button className={QUIET} onClick={onCancel}>
            {tr('workspace.cancel')}
          </button>
        </div>
      )}
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto [scrollbar-width:none]">
        {sheet.project && (
          <div className="flex flex-col">
            <SectionLabel text={tr('side.icons_project')}>
              <button className={QUIET} onClick={() => files.current?.click()}>
                {sheet.import}
              </button>
              <input ref={files} type="file" accept=".svg,image/svg+xml" multiple className="hidden" onChange={(event) => void importFiles(event.currentTarget)} />
            </SectionLabel>
            {row(sheet.project)}
          </div>
        )}
        {sheet.recent.length > 0 && (
          <div className="flex flex-col">
            <SectionLabel text={tr('side.icons_recent')} />
            {row(sheet.recent)}
          </div>
        )}
        {sheet.none ? (
          <div className="flex w-full flex-col items-center gap-2 py-12">
            <img src={drawn(DRAWINGS.noResult, dark)} width={240} height={180} alt="" className="flex-none" />
            <p className="m-0 text-center text-[15px] leading-5 font-semibold text-foreground">{tr('side.icons_none')}</p>
          </div>
        ) : (
          <div className={cn((sheet.project?.length || sheet.recent.length) && 'pt-3')}>{row(sheet.cells)}</div>
        )}
      </div>
    </div>
  );
}

function Thumb({ row, images }: { row: LibraryRow; images: Images | null }) {
  const target = useRef<HTMLCanvasElement>(null);
  useLayoutEffect(() => {
    const canvas = target.current;
    if (!canvas || !images) return;
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.round(70 * ratio);
    canvas.height = Math.round(50 * ratio);
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    const [ox, oy, zoom] = row.view;
    paint(ctx, row.shapes, { ox, oy, zoom }, images);
  });
  return (
    <span className="flex-none overflow-hidden rounded-[4px] border border-[var(--hairline)] bg-[var(--sheet)]">
      <canvas ref={target} className="block h-[50px] w-[70px]" />
    </span>
  );
}

function LibraryDrawer({
  editor,
  dark,
  images,
  picked,
  onInsert,
  onSave,
}: {
  editor: Editor;
  dark: boolean;
  images: Images | null;
  picked: boolean;
  onInsert: (text: string, index: number) => void;
  onSave: () => void;
}) {
  const [stamp, setStamp] = useState(0);
  const [renaming, setRenaming] = useState<number | null>(null);
  const text = JSON.stringify(storedLibrary());
  const rows: LibraryRow[] = useMemo(() => JSON.parse(editor.library_rows(text, dark)), [editor, text, dark, stamp]);
  const keep = (items: unknown[]) => {
    localStorage.setItem(LIBRARY_KEY, JSON.stringify(items));
    setStamp(stamp + 1);
  };
  const rename = (index: number, name: string) => {
    setRenaming(null);
    const items = storedLibrary() as { name: string }[];
    const item = items[index];
    if (!item || !name.trim()) return;
    item.name = name.trim();
    keep(items);
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-3 [scrollbar-width:none]">
      <div className={cn('flex flex-none flex-wrap gap-2 pt-3', rows.length ? 'pb-3' : 'pb-6')}>
        <button
          className={cn(QUIET, !picked && 'opacity-50')}
          onClick={() => {
            onSave();
            setStamp(stamp + 1);
          }}
        >
          {tr('side.library_save')}
        </button>
      </div>
      {rows.map((row, i) => (
        <div key={i} className={cn('flex items-center gap-1 text-[12.5px] font-medium', i + 1 < rows.length ? 'pb-1' : 'pb-4')}>
          {renaming === i ? (
            <span className="flex min-w-0 flex-1 items-center gap-2 p-2">
              <Thumb row={row} images={images} />
              <input
                autoFocus
                aria-label={tr('side.library_rename')}
                defaultValue={row.name}
                className={cn(FIELD, 'h-7 flex-1')}
                onBlur={(event) => rename(i, event.currentTarget.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') rename(i, event.currentTarget.value);
                  if (event.key === 'Escape') setRenaming(null);
                }}
              />
            </span>
          ) : (
            <button
              className="flex min-w-0 flex-1 items-center gap-2 rounded-[7px] p-2 text-left transition-colors duration-[120ms] hover:bg-accent"
              onClick={() => onInsert(text, i)}
            >
              <Thumb row={row} images={images} />
              <span className="min-w-0 flex-1 truncate">{row.name}</span>
            </button>
          )}
          <IconButton tip={tr('side.library_rename')} icon={deskIcons.pencil} onClick={() => setRenaming(i)} />
          <Confirm
            label={tr('side.library_delete')}
            title={tr('side.library_delete_title')}
            detail={tr('side.library_delete_detail', { name: row.name })}
            confirm={tr('side.library_delete_confirm')}
            onConfirm={() => keep(storedLibrary().filter((_, index) => index !== i))}
          />
        </div>
      ))}
    </div>
  );
}

/** The open drawer with its name and a close button on top. */
export function Drawer({
  name,
  editor,
  dark,
  images,
  changes,
  picked,
  onClose,
  onIcon,
  onCancelPick,
  onInsert,
  onSave,
  onImported,
}: {
  name: DrawerName;
  editor: Editor;
  dark: boolean;
  images: Images | null;
  changes: number;
  picked: boolean;
  onClose: () => void;
  onIcon: (id: string) => void;
  onCancelPick: () => void;
  onInsert: (text: string, index: number) => void;
  onSave: () => void;
  onImported: () => void;
}) {
  useEffect(() => () => editor.cancel_pick_service(), [editor]);
  return (
    <aside className="flex h-full flex-none flex-col border-r border-[var(--hairline)] bg-panel" style={{ width: DRAWER_W }}>
      <div className="flex h-9 flex-none items-center border-b border-[var(--hairline)] pr-1.5 pl-3">
        <span className="flex-1 text-[12.5px] leading-4 font-semibold">{tr(`side.${name}`)}</span>
        <IconButton tip={tr('shell.close')} icon={deskIcons.close} onClick={onClose} />
      </div>
      {name === 'icons' ? (
        <IconsDrawer editor={editor} dark={dark} changes={changes} onPick={onIcon} onCancel={onCancelPick} onImported={onImported} />
      ) : (
        <LibraryDrawer editor={editor} dark={dark} images={images} picked={picked} onInsert={onInsert} onSave={onSave} />
      )}
    </aside>
  );
}
