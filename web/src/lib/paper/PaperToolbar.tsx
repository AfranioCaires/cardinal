import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import { itemIcons, paperIcons } from './icons';
import { RailButton } from './PaperSide';
import type { Choices, Diagram, WriterState } from './writer';

// The desktop's document toolbar (crates/cardinal/src/paper/toolbar.rs): a 40 px row over the pages with the block's
// style, bold, italic and underline, text colour and highlight, alignment, the two lists and the Insert menu. Below
// 1100 px the four alignments fold into one menu.

const NARROW_W = 1100;
/** How long the pointer rests on a diagram of the picker before it is previewed (tokens.rs `PREVIEW_DELAY`). */
const PREVIEW_DELAY = 450;

/** A ghost control of the desktop (ui::control, 28 px): the hover and pressed washes, muted until it is on. */
export const CONTROL =
  'flex h-7 flex-none items-center rounded-md text-[12.5px] leading-4 font-normal outline-none transition-colors duration-[120ms] hover:bg-[var(--hover)] disabled:pointer-events-none data-[state=open]:bg-[var(--selected)]';
export const TOOL = cn(CONTROL, 'w-7 justify-center text-muted-foreground aria-pressed:bg-[var(--selected)] aria-pressed:text-foreground');
export const DROPDOWN = cn(CONTROL, 'gap-1 pr-1 pl-2');

const ALIGN_ICONS = [paperIcons.alignStart, paperIcons.alignCenter, paperIcons.alignEnd, paperIcons.alignJustify];
const ALIGN_LABELS = ['paper.align.start', 'paper.align.center', 'paper.align.end', 'paper.align.justify'];

export interface ToolbarActions {
  style: (index: number) => void;
  flag: (flag: number, on: boolean) => void;
  color: (index: number) => void;
  highlight: (index: number) => void;
  align: (index: number) => void;
  list: (ordered: boolean) => void;
  /** Puts item `index` of Insert group `group` in the paper; `diagrams` when it asks for one of the project's. */
  insert: (group: number, index: number) => string;
  diagram: (id: string) => void;
  /** The diagram `id` as the picker previews it: its SVG and its counts in words. */
  preview: (id: string) => [string, string] | null;
  /** Asks for a picture file to put in the paper. */
  picture: () => void;
  /** Gives the keys back to the page after a menu closes. */
  write: () => void;
}

export function Tip({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  );
}

export function Chevron() {
  return <Icon svg={paperIcons.chevron} size={12} className="text-muted-foreground" />;
}

export function Divider() {
  return <span aria-hidden className="mx-2 h-4 w-px flex-none bg-[var(--hairline)]" />;
}

/** An icon with a bar of `color` under it, as the colour menus show the current colour. */
function Swatched({ svg, color }: { svg: string; color: string | null }) {
  return (
    <span className="relative block size-4 text-muted-foreground">
      <Icon svg={svg} size={15} />
      <span className="absolute right-[3px] bottom-[-2px] left-[3px] h-[2.5px] rounded-[3px]" style={{ background: color ?? 'transparent' }} />
    </span>
  );
}

function ColorMenu({
  label,
  svg,
  shown,
  choices,
  disabled,
  onPick,
  onClosed,
}: {
  label: string;
  svg: string;
  shown: string | null;
  choices: [string, string | null][];
  disabled: boolean;
  onPick: (index: number) => void;
  onClosed: () => void;
}) {
  return (
    <DropdownMenu modal={false}>
      <Tip label={label}>
        <DropdownMenuTrigger asChild>
          <button className={DROPDOWN} aria-label={label} disabled={disabled}>
            <Swatched svg={svg} color={shown} />
            <Chevron />
          </button>
        </DropdownMenuTrigger>
      </Tip>
      <DropdownMenuContent desk align="start" sideOffset={2} onCloseAutoFocus={(event) => (event.preventDefault(), onClosed())}>
        {choices.map(([name, color], index) => (
          <DropdownMenuItem desk key={name} onSelect={() => onPick(index)}>
            <span className="size-3.5 flex-none rounded-[3px] shadow-[inset_0_0_0_1px_var(--hairline-strong)]" style={{ background: color ?? undefined }} />
            {name}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** The list of the project's diagrams beside the Insert menu, with the one under the pointer previewed under it
 * (insert.rs `render_diagram_picker`). */
function Picker({ diagrams, search, onSearch, actions, onPicked }: { diagrams: Diagram[]; search: string; onSearch: (text: string) => void; actions: ToolbarActions; onPicked: () => void }) {
  const [hovered, setHovered] = useState<string | null>(null);
  const timer = useRef(0);
  useEffect(() => () => clearTimeout(timer.current), []);
  const shown = diagrams.find((diagram) => diagram.id === hovered) ?? diagrams[0];
  const preview = shown ? actions.preview(shown.id) : null;
  return (
    <div className="flex w-[340px] flex-col rounded-[12px] bg-[var(--raised)] p-1 text-foreground shadow-[var(--float-shadow),inset_0_0_0_1px_var(--hairline)]">
      <label className="mb-1 flex h-7 items-center gap-1 rounded-md border border-input bg-background px-2 focus-within:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]">
        <Icon svg={paperIcons.search} size={14} className="flex-none text-muted-foreground" />
        <input
          autoFocus
          value={search}
          onChange={(event) => onSearch(event.target.value)}
          aria-label={tr('paper.insert.search_project')}
          placeholder={tr('paper.insert.search_project')}
          className="h-full min-w-0 flex-1 bg-transparent text-[12.5px] outline-none placeholder:text-faint"
        />
      </label>
      {diagrams.map((diagram) => (
        <button
          key={diagram.id}
          aria-label={diagram.name}
          className={cn(
            'flex h-7 w-full flex-none items-center gap-2 rounded-[7px] px-2 text-left text-[12.5px] leading-4 outline-none transition-colors duration-[120ms] hover:bg-[var(--hover)]',
            shown?.id === diagram.id && 'bg-[var(--selected)] hover:bg-[var(--selected)]',
          )}
          onPointerEnter={() => {
            clearTimeout(timer.current);
            if (hovered === diagram.id) return;
            timer.current = window.setTimeout(() => setHovered(diagram.id), PREVIEW_DELAY);
          }}
          onPointerLeave={() => clearTimeout(timer.current)}
          onClick={() => {
            actions.diagram(diagram.id);
            onPicked();
          }}
        >
          <span className="flex h-[18px] w-8 flex-none items-center justify-center rounded-[4px] bg-[var(--recessed)] font-mono text-[11px] leading-[14px] text-muted-foreground">{diagram.chip}</span>
          <span className="min-w-0 flex-1 truncate">{diagram.name}</span>
          {diagram.used && <span className="flex-none text-[11.5px] leading-4 text-muted-foreground">{diagram.used}</span>}
        </button>
      ))}
      {preview && (
        <>
          <div className="-mx-1 my-1 h-px bg-[var(--hairline)]" />
          <div className="px-2 pt-2 pb-1">
            <div
              className="h-24 overflow-hidden rounded-[6px] border border-[var(--hairline)] bg-white p-2 dark:bg-[var(--panel)] [&>svg]:block [&>svg]:size-full"
              dangerouslySetInnerHTML={{ __html: preview[0] }}
            />
            <div className="mt-1 text-[12.5px] leading-4 text-muted-foreground">{preview[1]}</div>
          </div>
        </>
      )}
    </div>
  );
}

/** The Insert menu (paper/insert.rs): its items in three titled groups, and the project's diagrams beside them. */
function InsertMenu({ choices, diagrams, actions }: { choices: Choices; diagrams: () => Diagram[]; actions: ToolbarActions }) {
  const [open, setOpen] = useState(false);
  const [picking, setPicking] = useState<Diagram[] | null>(null);
  const [search, setSearch] = useState('');
  const groups = [tr('paper.insert.group_project'), tr('paper.insert.group_text'), tr('paper.insert.group_page')];
  const shown = (picking ?? []).filter((diagram) => !search.trim() || diagram.name.toLowerCase().includes(search.trim().toLowerCase()));
  const close = () => {
    setOpen(false);
    setPicking(null);
    setSearch('');
  };
  return (
    <Popover open={open} onOpenChange={(next) => (next ? setOpen(true) : close())}>
      <PopoverTrigger asChild>
        <button className={cn(DROPDOWN, 'text-foreground', open && 'bg-[var(--selected)]')}>
          {tr('paper.insert.label')}
          <Chevron />
        </button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        side="bottom"
        sideOffset={2}
        alignOffset={-2}
        className="flex w-auto items-start gap-1 border-0 bg-transparent p-0 shadow-none"
        onOpenAutoFocus={(event) => event.preventDefault()}
        onCloseAutoFocus={(event) => (event.preventDefault(), actions.write())}
      >
        <div role="menu" className="flex w-[224px] flex-col rounded-[12px] bg-[var(--raised)] p-1 text-foreground shadow-[var(--float-shadow),inset_0_0_0_1px_var(--hairline)]">
          {choices.insert.map((items, group) => (
            <div key={group} className="flex flex-col">
              {group > 0 && <div className="-mx-1 my-1 h-px bg-[var(--hairline)]" />}
              <div className="px-2 pt-2 pb-1 font-mono text-[11px] leading-[14px] text-muted-foreground">{groups[group]}</div>
              {items.map((item, index) => {
                const opens = group === 0 && index === 0;
                return (
                  <button
                    key={item.label}
                    role="menuitem"
                    className={cn(
                      'flex h-7 w-full items-center gap-1 rounded-[7px] px-2 text-left text-[12.5px] leading-4 outline-none transition-colors duration-[120ms] hover:bg-[var(--hover)] focus-visible:bg-[var(--hover)]',
                      opens && picking && 'bg-[var(--selected)]',
                    )}
                    onClick={() => {
                      const asked = actions.insert(group, index);
                      if (asked === 'diagrams') {
                        setPicking(diagrams());
                        return;
                      }
                      close();
                      if (asked === 'picture') actions.picture();
                    }}
                  >
                    <Icon svg={itemIcons[item.icon] ?? paperIcons.network} size={15} className="text-muted-foreground" />
                    <span className="min-w-0 flex-1 truncate">{item.label}</span>
                    {opens && <Icon svg={paperIcons.chevron} size={12} className="-rotate-90 text-muted-foreground" />}
                  </button>
                );
              })}
            </div>
          ))}
        </div>
        {picking && <Picker diagrams={shown} search={search} onSearch={setSearch} actions={actions} onPicked={close} />}
      </PopoverContent>
    </Popover>
  );
}

/** The document toolbar, acting through `actions` on what `state` says is selected. */
export function PaperToolbar({
  state,
  choices,
  width,
  diagrams,
  actions,
  sideShown,
  onShowSide,
}: {
  state: WriterState;
  choices: Choices;
  /** The window's width, which folds the alignments below 1100 px. */
  width: number;
  diagrams: () => Diagram[];
  actions: ToolbarActions;
  /** Whether the side panel shows; when it does not, the toolbar ends with the button that shows it. */
  sideShown: boolean;
  onShowSide: () => void;
}) {
  const closed = (event: Event) => {
    event.preventDefault();
    actions.write();
  };
  const flags: [number, boolean, string, string][] = [
    [0, state.bold, paperIcons.bold, tr('paper.mark.bold')],
    [1, state.italic, paperIcons.italic, tr('paper.mark.italic')],
    [2, state.underline, paperIcons.underline, tr('paper.mark.underline')],
  ];
  const lists: [boolean, string, string][] = [
    [false, paperIcons.list, tr('paper.style.bullets')],
    [true, paperIcons.listOrdered, tr('paper.style.numbers')],
  ];
  const selected = state.align !== null || state.writable || state.block !== null;
  return (
    <div role="toolbar" className="flex h-10 flex-none items-center gap-1 overflow-hidden border-b border-[var(--hairline)] bg-[var(--chrome)] px-2">
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <button className={cn(DROPDOWN, 'text-foreground')} aria-label={tr('paper.style.label')} disabled={!state.writable}>
            {/* Every name takes a zero-height slot, so the button is as wide as the longest in the language. */}
            <span className="relative flex flex-col whitespace-nowrap">
              {choices.styles.map((name) => (
                <span key={name} aria-hidden className="h-0 overflow-hidden">
                  {name}
                </span>
              ))}
              <span className="absolute inset-y-0 left-0 flex items-center">{state.style}</span>
            </span>
            <Chevron />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent desk align="start" sideOffset={2} onCloseAutoFocus={closed}>
          {choices.styles.map((name, index) => (
            <DropdownMenuItem desk key={name} onSelect={() => actions.style(index)}>
              <span className="flex-1">{name}</span>
              {state.styleIndex === index && <Icon svg={paperIcons.check} size={14} />}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <Divider />
      {flags.map(([flag, on, svg, label]) => (
        <Tip key={flag} label={label}>
          <button className={TOOL} aria-label={label} aria-pressed={on} disabled={!state.marking} onMouseDown={(event) => event.preventDefault()} onClick={() => actions.flag(flag, !on)}>
            <Icon svg={svg} size={15} />
          </button>
        </Tip>
      ))}
      <Divider />
      <ColorMenu
        label={tr('paper.mark.color')}
        svg={paperIcons.baseline}
        shown={state.color ?? 'var(--text)'}
        choices={choices.colors}
        disabled={!state.marking}
        onPick={actions.color}
        onClosed={actions.write}
      />
      <ColorMenu
        label={tr('paper.mark.highlight')}
        svg={paperIcons.highlighter}
        shown={null}
        choices={choices.highlights}
        disabled={!state.marking}
        onPick={actions.highlight}
        onClosed={actions.write}
      />
      <Divider />
      {width < NARROW_W ? (
        <DropdownMenu modal={false}>
          <Tip label={tr('paper.align.label')}>
            <DropdownMenuTrigger asChild>
              <button className={DROPDOWN} aria-label={tr('paper.align.label')} disabled={!selected}>
                <Icon svg={ALIGN_ICONS[state.align ?? 0] ?? paperIcons.alignStart} size={15} className="text-muted-foreground" />
                <Chevron />
              </button>
            </DropdownMenuTrigger>
          </Tip>
          <DropdownMenuContent desk align="start" sideOffset={2} onCloseAutoFocus={closed}>
            {ALIGN_ICONS.map((svg, index) => (
              <DropdownMenuItem desk key={index} onSelect={() => actions.align(index)}>
                <Icon svg={svg} size={15} className="text-muted-foreground" />
                <span className="flex-1">{tr(ALIGN_LABELS[index] ?? '')}</span>
                {state.align === index && <Icon svg={paperIcons.check} size={14} />}
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      ) : (
        ALIGN_ICONS.map((svg, index) => {
          const label = tr(ALIGN_LABELS[index] ?? '');
          return (
            <Tip key={index} label={label}>
              <button className={TOOL} aria-label={label} aria-pressed={state.align === index} disabled={!selected} onMouseDown={(event) => event.preventDefault()} onClick={() => actions.align(index)}>
                <Icon svg={svg} size={15} />
              </button>
            </Tip>
          );
        })
      )}
      <Divider />
      {lists.map(([ordered, svg, label]) => {
        const on = state.list === (ordered ? 'numbers' : 'bullets');
        return (
          <Tip key={label} label={label}>
            <button className={TOOL} aria-label={label} aria-pressed={on} disabled={!state.writable} onMouseDown={(event) => event.preventDefault()} onClick={() => actions.list(ordered)}>
              <Icon svg={svg} size={15} />
            </button>
          </Tip>
        );
      })}
      <Divider />
      <InsertMenu choices={choices} diagrams={diagrams} actions={actions} />
      {!sideShown && (
        <>
          <span className="flex-1" />
          <RailButton label={tr('side.show_panel')} icon={paperIcons.panelOpen} onClick={onShowSide} />
        </>
      )}
    </div>
  );
}
