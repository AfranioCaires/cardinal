import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuTrigger } from '@/components/ui/context-menu';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { ScrollArea } from '@/components/ui/scroll-area';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import * as homeIcons from '../home/icons';
import { tr } from '../i18n';
import { FIELD, QUIET } from '../desk/Inspector';
import { paperIcons } from '../paper/icons';
import { RailButton, SEGMENT, SEGMENTS } from '../paper/PaperSide';
import { Chevron, Divider, DROPDOWN, Tip, TOOL } from '../paper/PaperToolbar';
import { SlideSheet, type Sheet } from './Sheet';
import type { Deck, DeckState, Region } from './deck';

// The slide editor (crates/cardinal/src/slides): the filmstrip with its "+" and the thumbnails' actions, the slide
// fitted on the stage with its title and text columns written in place and its notes under it, and the inspector's
// Slide, Notes and Transition tabs.

/** The filmstrip's thumbnails, the room around the slide on the stage and the height kept under it for the notes
 * (slides/filmstrip.rs `THUMB_W`, slides/stage.rs `STAGE_PAD`, `NOTES_H`). */
const THUMB_W = 148;
const STAGE_PAD = 28;
const NOTES_H = 156;
/** The pictures of the layouts in the "+" grid (filmstrip.rs `LAYOUT_W`). */
const LAYOUT_W = 72;
/** The size of a slide's text in slide pixels (cardinal_paper::slides `BODY` over `POINTS`). */
const BODY_PX = 20 / 0.75;

export interface SlidePage {
  svg: string;
  w: number;
  h: number;
}

type Target = 'title' | 'body' | 'aside';

/** A layout as the "+" grid pictures it (filmstrip.rs `layout_picture`). */
function LayoutPicture({ index }: { index: number }) {
  const bar = (w: number, h: number) => <span className="block rounded-[3px] bg-[var(--text-muted)]" style={{ width: `${w * 100}%`, height: h }} />;
  const lines = (
    <span className="flex flex-col gap-0.5">
      {[1, 0.9, 0.7].map((w) => (
        <span key={w} className="block h-0.5 rounded-[3px] bg-[var(--hairline-strong)]" style={{ width: `${w * 100}%` }} />
      ))}
    </span>
  );
  const figure = <span className="block min-h-0 flex-1 rounded-[3px] border border-[var(--hairline-strong)]" />;
  const parts: ReactNode[][] = [
    [bar(0.7, 5)],
    [bar(0.6, 4), lines],
    [bar(0.6, 4), figure],
    [
      bar(0.6, 4),
      <span key="row" className="flex min-h-0 flex-1 gap-1">
        <span className="flex-1">{lines}</span>
        {figure}
      </span>,
    ],
    [],
  ];
  return (
    <span
      className={cn('flex flex-col gap-1 rounded-[3px] border border-[var(--hairline)] bg-[var(--sheet)] p-1.5', index === 0 && 'justify-center')}
      style={{ width: LAYOUT_W, height: (LAYOUT_W * 9) / 16 }}
    >
      {(parts[index] ?? []).map((part, i) => (
        <span key={i} className="contents">
          {part}
        </span>
      ))}
    </span>
  );
}

function Filmstrip({ deck, sheets, state, onChange }: { deck: Deck; sheets: Sheet[]; state: DeckState; onChange: (laidOut: boolean) => void }) {
  const [adding, setAdding] = useState(false);
  const [dropAt, setDropAt] = useState<number | null>(null);
  const dragged = useRef<number | null>(null);
  const act = (change: () => boolean) => {
    if (change()) onChange(true);
  };
  return (
    <aside className="flex min-h-0 flex-col border-r border-[var(--hairline)] bg-panel">
      <div className="flex h-10 flex-none items-center gap-2 pr-2 pl-3">
        <span className="text-[12.5px] leading-4 font-semibold">{tr('slides.slides')}</span>
        <span className="font-mono text-[11.5px] leading-4 text-muted-foreground">{sheets.length}</span>
        <span className="flex-1" />
        <Popover open={adding} onOpenChange={setAdding}>
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button aria-label={tr('slides.add')} className="grid size-7 place-items-center rounded-md transition-colors duration-[120ms] hover:bg-[var(--hover)]">
                  <Icon svg={homeIcons.plus} size={16} />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>{tr('slides.add')}</TooltipContent>
          </Tooltip>
          <PopoverContent align="start" className="w-auto p-2">
            <div className="flex flex-col gap-2">
              <span className="px-1 text-[11.5px] leading-4 text-muted-foreground">{tr('slides.new_layout')}</span>
              <div className="flex flex-wrap gap-2" style={{ width: (LAYOUT_W + 8) * 3 + 16 }}>
                {state.layouts.map((name, i) => (
                  <button
                    key={name}
                    aria-label={name}
                    className="flex flex-col gap-1 rounded-[4px] p-1 text-left transition-colors duration-[120ms] hover:bg-[var(--hover)]"
                    onClick={() => {
                      setAdding(false);
                      act(() => deck.add_slide(i));
                    }}
                  >
                    <LayoutPicture index={i} />
                    <span className="text-[11.5px] leading-4 text-foreground">{name}</span>
                  </button>
                ))}
              </div>
            </div>
          </PopoverContent>
        </Popover>
      </div>
      <ScrollArea className="min-h-0 flex-1">
        <div className="flex flex-col gap-2 px-2 pb-3" role="listbox" aria-label={tr('slides.slides')}>
          {sheets.map((sheet, i) => (
            <ContextMenu key={i}>
              <ContextMenuTrigger asChild>
                <button
                  role="option"
                  aria-selected={i === state.selected}
                  draggable
                  className={cn('group relative flex items-start gap-2 py-1 text-left outline-none', dropAt === i && 'before:absolute before:-top-1 before:right-0 before:left-5 before:h-0.5 before:bg-[var(--accent)]')}
                  onClick={() => {
                    deck.select(i);
                    onChange(false);
                  }}
                  onContextMenu={() => {
                    deck.select(i);
                    onChange(false);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === 'Delete' || event.key === 'Backspace') {
                      event.preventDefault();
                      act(() => deck.remove());
                    }
                  }}
                  onDragStart={(event) => {
                    dragged.current = i;
                    event.dataTransfer.effectAllowed = 'move';
                  }}
                  onDragOver={(event) => {
                    if (dragged.current === null) return;
                    event.preventDefault();
                    const box = event.currentTarget.getBoundingClientRect();
                    setDropAt(event.clientY < box.top + box.height / 2 ? i : i + 1);
                  }}
                  onDragEnd={() => {
                    dragged.current = null;
                    setDropAt(null);
                  }}
                  onDrop={(event) => {
                    event.preventDefault();
                    const from = dragged.current;
                    const to = dropAt;
                    dragged.current = null;
                    setDropAt(null);
                    if (from === null || to === null) return;
                    deck.select(from);
                    act(() => deck.move_to(to > from ? to - 1 : to));
                  }}
                >
                  <span className={cn('w-3.5 flex-none text-right font-mono text-[11px] leading-[14px]', i === state.selected ? 'text-foreground' : 'text-muted-foreground')}>{i + 1}</span>
                  <span
                    className={cn(
                      'block flex-none overflow-hidden rounded-[4px] transition-shadow duration-[120ms]',
                      i === state.selected ? 'shadow-[0_0_0_2px_var(--text)]' : 'shadow-[0_0_0_1px_var(--hairline)] group-hover:shadow-[0_0_0_1px_var(--text-faint)]',
                    )}
                  >
                    <SlideSheet sheet={sheet} scale={THUMB_W / sheet.width} />
                  </span>
                </button>
              </ContextMenuTrigger>
              <ContextMenuContent>
                <ContextMenuItem onSelect={() => act(() => deck.duplicate())}>{tr('slides.duplicate')}</ContextMenuItem>
                <ContextMenuSeparator />
                <ContextMenuItem disabled={state.slides < 2} onSelect={() => act(() => deck.remove())}>
                  {tr('slides.remove')}
                </ContextMenuItem>
              </ContextMenuContent>
            </ContextMenu>
          ))}
        </div>
      </ScrollArea>
    </aside>
  );
}

/** Where a box's selection is, in bytes of its text, for the toolbar's marks. */
export interface Selection {
  target: Target;
  start: number;
  end: number;
}

function bytes(text: string, at: number) {
  return new TextEncoder().encode(text.slice(0, at)).length;
}

/**
 * A region of the slide written in place: a click opens a box over it in the region's type, kept as typed while it
 * has the focus. A column's box spaces its lines as the slide spaces its blocks.
 */
function RegionBox({
  target,
  bounds,
  scale,
  text,
  label,
  editing,
  onEdit,
  onWrite,
  onSelect,
  onDone,
  type,
}: {
  target: Target;
  bounds: Region;
  scale: number;
  text: string;
  label: string;
  editing: boolean;
  onEdit: () => void;
  onWrite: (text: string) => void;
  onSelect: (selection: Selection | null) => void;
  onDone: () => void;
  type: CSSProperties;
}) {
  const box = useRef<HTMLTextAreaElement>(null);
  const [typed, setTyped] = useState(text);
  useEffect(() => {
    if (!editing) setTyped(text);
  }, [text, editing]);
  useLayoutEffect(() => {
    const area = box.current;
    if (!area || !editing) return;
    area.focus({ preventScroll: true });
    area.setSelectionRange(area.value.length, area.value.length);
  }, [editing]);
  useEffect(() => {
    if (!editing) return;
    // Selection changes in a text box reach the document's selectionchange, whatever moved them.
    const moved = () => {
      const area = box.current;
      if (area && document.activeElement === area) onSelect({ target, start: bytes(area.value, area.selectionStart), end: bytes(area.value, area.selectionEnd) });
    };
    document.addEventListener('selectionchange', moved);
    return () => document.removeEventListener('selectionchange', moved);
  }, [editing, target, onSelect]);
  const place = { left: bounds.x * scale, top: bounds.y * scale, width: bounds.w * scale, height: bounds.h * scale };
  if (!editing) return <button aria-label={label} className="absolute cursor-text rounded-[2px] outline-none focus-visible:shadow-[0_0_0_2px_var(--accent)]" style={place} onClick={onEdit} />;
  return (
    <div className={cn('absolute z-10 flex flex-col', target === 'title' && 'justify-end')} style={place}>
      <textarea
        ref={box}
        aria-label={label}
        spellCheck={false}
        rows={target === 'title' ? 1 : 3}
        className={cn('block w-full resize-none overflow-hidden border-0 bg-transparent p-0 outline-none', target !== 'title' && 'h-full')}
        style={type}
        value={typed}
        onChange={(event) => {
          const value = target === 'title' ? event.currentTarget.value.replace(/\n/g, ' ') : event.currentTarget.value;
          setTyped(value);
          onWrite(value);
        }}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === 'Escape' || (target === 'title' && event.key === 'Enter')) {
            event.preventDefault();
            event.currentTarget.blur();
          }
        }}
        onBlur={onDone}
      />
    </div>
  );
}

/** Notes typed under the slide or in the Notes tab: live in the presentation, one step when left. */
function NotesBox({ deck, text, className, rows, onDone }: { deck: Deck; text: string; className: string; rows: number; onDone: () => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  return (
    <textarea
      aria-label={tr('slides.notes')}
      rows={rows}
      className={cn('m-0 resize-none outline-none', className)}
      value={typed ?? text}
      onFocus={() => setTyped(text)}
      onChange={(event) => {
        setTyped(event.currentTarget.value);
        deck.write('notes', event.currentTarget.value);
      }}
      onKeyDown={(event) => event.stopPropagation()}
      onBlur={() => {
        setTyped(null);
        deck.commit();
        onDone();
      }}
    />
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-8 items-center gap-2">
      <span className="w-[72px] flex-none truncate text-[12.5px] leading-4 text-muted-foreground">{label}</span>
      <div className="flex min-w-0 flex-1 items-center">{children}</div>
    </div>
  );
}

function Pick({ label, choices, chosen, onPick }: { label: string; choices: { value: string; label: string }[]; chosen: string; onPick: (value: string) => void }) {
  return (
    <Select value={chosen} onValueChange={onPick}>
      <SelectTrigger aria-label={label} className="w-full bg-transparent">
        <SelectValue placeholder={label} />
      </SelectTrigger>
      <SelectContent>
        {choices.map((choice) => (
          <SelectItem key={choice.value || '-'} value={choice.value || '-'}>
            <span className="truncate whitespace-pre">{choice.label}</span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function Segments({ label, labels, chosen, onPick }: { label: string; labels: string[]; chosen: number; onPick: (index: number) => void }) {
  return (
    <ToggleGroup type="single" aria-label={label} className={cn(SEGMENTS, 'w-fit')} value={String(chosen)} onValueChange={(value) => value && onPick(Number(value))}>
      {labels.map((name, i) => (
        <ToggleGroupItem key={name} value={String(i)} className={SEGMENT}>
          {name}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

/** A text of the inspector, set when it loses the focus or on Enter. */
function Field({ label, value, placeholder, onSet }: { label: string; value: string; placeholder?: string; onSet: (text: string) => void }) {
  const [typing, setTyping] = useState<string | null>(null);
  return (
    <input
      aria-label={label}
      className={cn(FIELD, 'h-7 bg-transparent')}
      value={typing ?? value}
      placeholder={placeholder}
      onFocus={() => setTyping(value)}
      onChange={(event) => setTyping(event.currentTarget.value)}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === 'Enter') event.currentTarget.blur();
      }}
      onBlur={() => {
        if (typing !== null && typing !== value) onSet(typing);
        setTyping(null);
      }}
    />
  );
}

/** The rows of a slide's reveal steps (inspector.rs `render_slide_tab`): the one previewed picked, the later ones
 * faded with their eye shut. */
function Steps({ steps, step, onPreview }: { steps: string[]; step: number | null; onPreview: (index: number) => void }) {
  return (
    <>
      {steps.map((name, i) => {
        const later = step !== null && i > step;
        return (
          <button
            key={i}
            aria-label={name}
            aria-pressed={step === i}
            className="flex h-7 w-full flex-none items-center gap-2 rounded-[7px] px-2 text-left text-[12.5px] transition-colors duration-[120ms] hover:bg-[var(--hover)] aria-pressed:bg-[var(--selected)]"
            onClick={() => onPreview(i)}
          >
            <Icon svg={later ? paperIcons.eyeOff : paperIcons.eye} size={15} className="flex-none text-muted-foreground" />
            <span className={cn('min-w-0 flex-1 truncate', later ? 'text-[var(--text-faint)]' : 'text-foreground')}>{name}</span>
            <span className="font-mono text-[11px] leading-[14px] text-muted-foreground">{i + 1}</span>
          </button>
        );
      })}
    </>
  );
}

/** The inspector's group heading (ui.rs `section_label`). */
function SectionHeading({ children }: { children: ReactNode }) {
  return <h3 className="m-0 pt-3 pb-1 text-[11.5px] leading-4 font-semibold text-muted-foreground">{children}</h3>;
}

function Inspector({ deck, state, onChange, onSay }: { deck: Deck; state: DeckState; onChange: (laidOut: boolean) => void; onSay: (text: string) => void }) {
  const [tab, setTab] = useState(0);
  const act = (change: () => boolean) => {
    if (change()) onChange(true);
  };
  return (
    <aside className="flex min-h-0 w-80 flex-none flex-col border-l border-[var(--hairline)] bg-[var(--panel)]" aria-label={tr('slides.slide_n', { n: state.selected + 1 })}>
      <div className="flex h-10 flex-none items-center border-b border-[var(--hairline)] px-3 text-[12.5px] leading-4 font-semibold">{tr('slides.slide_n', { n: state.selected + 1 })}</div>
      <div className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-3 [scrollbar-width:none]">
        <Segments label={tr('slides.tab.slide')} labels={[tr('slides.tab.slide'), tr('slides.tab.notes'), tr('slides.tab.transition')]} chosen={tab} onPick={setTab} />
        {tab === 0 && (
          <div className="flex flex-col pt-2">
            <Row label={tr('slides.layout.label')}>
              <Pick
                label={tr('slides.layout.label')}
                choices={state.layouts.map((name, i) => ({ value: String(i), label: name }))}
                chosen={String(state.layout)}
                onPick={(value) => act(() => deck.set_layout(Number(value)))}
              />
            </Row>
            <Row label={tr('slides.title')}>
              <Field
                label={tr('slides.title')}
                value={state.title}
                onSet={(text) => {
                  deck.write('title', text);
                  deck.commit();
                  onChange(true);
                }}
              />
            </Row>
            {state.diagrams && (
              <>
                <SectionHeading>{tr('slides.diagram')}</SectionHeading>
                <Row label={tr('slides.origin')}>
                  <Pick
                    label={tr('slides.origin')}
                    choices={state.diagrams[0]}
                    chosen={state.diagrams[1] || '-'}
                    onPick={(value) => act(() => deck.set_diagram(value === '-' ? '' : value))}
                  />
                </Row>
                {state.linked && (
                  <>
                    <Row label={tr('slides.crop.label')}>
                      <Segments
                        label={tr('slides.crop.label')}
                        labels={[tr('slides.crop.whole'), tr('slides.crop.area')]}
                        chosen={state.linked.crop}
                        onPick={(index) => deck.pick_crop(index === 1) && onChange(index === 0)}
                      />
                    </Row>
                    <Row label={tr('slides.link')}>
                      <span className="flex items-center gap-2 text-[12.5px] leading-4">
                        <Icon svg={paperIcons.link} size={15} className="text-muted-foreground" />
                        {state.linked.found ? tr('slides.linked') : tr('paper.missing_diagram')}
                      </span>
                    </Row>
                    {state.linked.tour && (
                      <div className="pt-2">
                        <button className={cn(QUIET, 'w-full')} onClick={() => act(() => deck.add_tour())}>
                          {state.linked.tour}
                        </button>
                      </div>
                    )}
                    <SectionHeading>{tr('slides.reveal.label')}</SectionHeading>
                    <Row label={tr('slides.reveal.mode')}>
                      <Segments
                        label={tr('slides.reveal.mode')}
                        labels={[tr('slides.reveal.all'), tr('slides.reveal.by_layer')]}
                        chosen={state.linked.steps.length > 0 ? 1 : 0}
                        onPick={(index) => {
                          if (deck.pick_reveal(index === 1)) onChange(true);
                          else onSay(tr('slides.no_layers'));
                        }}
                      />
                    </Row>
                    <Steps
                      steps={state.linked.steps}
                      step={state.linked.step}
                      onPreview={(index) => {
                        deck.preview_step(index);
                        onChange(false);
                      }}
                    />
                  </>
                )}
              </>
            )}
          </div>
        )}
        {tab === 1 && (
          <div className="flex flex-col gap-2 pt-2">
            <span className="text-[12.5px] leading-4 font-semibold">{tr('slides.presenter_notes')}</span>
            <NotesBox deck={deck} text={state.notes} rows={12} className="rounded-[7px] border border-[var(--hairline)] bg-[var(--raised)] p-2 text-[13px] leading-5" onDone={() => onChange(false)} />
            <Row label={tr('slides.duration')}>
              <Field
                label={tr('slides.duration')}
                value={state.duration}
                placeholder="0:00"
                onSet={(text) => {
                  if (deck.set_duration(text)) onChange(false);
                  else onSay(tr('slides.bad_duration'));
                }}
              />
            </Row>
          </div>
        )}
        {tab === 2 && (
          <div className="pt-2">
            <Row label={tr('slides.transition.label')}>
              <Segments label={tr('slides.transition.label')} labels={state.transitions} chosen={state.transition} onPick={(index) => act(() => deck.set_transition(index))} />
            </Row>
          </div>
        )}
      </div>
    </aside>
  );
}

/** The toolbar row over the slide (slides.rs `render_slides_toolbar`): the layout of the slide shown, bold, italic and
 * underline for the text last selected, the zoom, and the button that shows a hidden side panel. */
function SlideToolbar({
  deck,
  state,
  scale,
  selection,
  sideShown,
  onShowSide,
  onChange,
}: {
  deck: Deck;
  state: DeckState;
  scale: number;
  selection: Selection | null;
  sideShown: boolean;
  onShowSide: () => void;
  onChange: (laidOut: boolean) => void;
}) {
  const marking = selection !== null && selection.start < selection.end;
  const marks = marking ? Array.from(deck.marks(selection.target, selection.start, selection.end)) : [0, 0, 0];
  const flags: [string, string, string][] = [
    ['bold', paperIcons.bold, tr('paper.mark.bold')],
    ['italic', paperIcons.italic, tr('paper.mark.italic')],
    ['underline', paperIcons.underline, tr('paper.mark.underline')],
  ];
  return (
    <div role="toolbar" className={cn('row-start-2 flex h-10 flex-none items-center gap-1 overflow-hidden border-b border-[var(--hairline)] bg-[var(--chrome)] px-2', sideShown ? 'col-start-1' : 'col-span-2 col-start-1')}>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <button className={cn(DROPDOWN, 'text-foreground')} aria-label={tr('slides.layout.label')}>
            <span className="whitespace-nowrap">{state.layouts[state.layout]}</span>
            <Chevron />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent desk align="start" sideOffset={2}>
          {state.layouts.map((name, index) => (
            <DropdownMenuItem desk key={name} onSelect={() => deck.set_layout(index) && onChange(true)}>
              <span className="flex-1">{name}</span>
              {state.layout === index && <Icon svg={paperIcons.check} size={14} />}
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
      <Divider />
      {flags.map(([flag, svg, label], i) => (
        <Tip key={flag} label={label}>
          <button
            className={TOOL}
            aria-label={label}
            aria-pressed={marks[i] === 1}
            disabled={!marking}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => selection && deck.mark(selection.target, selection.start, selection.end, flag) && onChange(true)}
          >
            <Icon svg={svg} size={15} />
          </button>
        </Tip>
      ))}
      <span className="flex-1" />
      <span className="pr-2 font-mono text-[11.5px] leading-4 text-muted-foreground">{`${Math.round(scale * 100)}%`}</span>
      {!sideShown && <RailButton label={tr('side.show_panel')} icon={paperIcons.panelOpen} onClick={onShowSide} />}
    </div>
  );
}

/** The drag that chooses the area of a slide's diagram (stage.rs `render_diagram_slot` while cropping): a crosshair
 * over the diagram drawn whole, the area chosen dashed over it, kept when the press is let go. */
function Cropper({ bounds, frame, area, scale, onCrop }: { bounds: Region; frame: Region; area: Region | null; scale: number; onCrop: (from: [number, number], to: [number, number]) => void }) {
  const [drag, setDrag] = useState<{ from: [number, number]; to: [number, number] } | null>(null);
  // The drawing fits its frame (floored and ceiled as the SVG's view box is) in the region, centred.
  const [x, y] = [Math.floor(frame.x), Math.floor(frame.y)];
  const [w, h] = [Math.ceil(frame.w), Math.ceil(frame.h)];
  const zoom = Math.min(bounds.w / Math.max(w, 1), bounds.h / Math.max(h, 1)) * scale;
  const left = (bounds.w * scale - w * zoom) / 2 - x * zoom;
  const top = (bounds.h * scale - h * zoom) / 2 - y * zoom;
  const toDiagram = (event: ReactPointerEvent<HTMLDivElement>): [number, number] => {
    const box = event.currentTarget.getBoundingClientRect();
    return [(event.clientX - box.left - left) / zoom, (event.clientY - box.top - top) / zoom];
  };
  const shown = drag
    ? { x: Math.min(drag.from[0], drag.to[0]), y: Math.min(drag.from[1], drag.to[1]), w: Math.abs(drag.to[0] - drag.from[0]), h: Math.abs(drag.to[1] - drag.from[1]) }
    : area;
  return (
    <div
      className="absolute cursor-crosshair"
      style={{ left: bounds.x * scale, top: bounds.y * scale, width: bounds.w * scale, height: bounds.h * scale }}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.stopPropagation();
        event.currentTarget.setPointerCapture(event.pointerId);
        const at = toDiagram(event);
        setDrag({ from: at, to: at });
      }}
      onPointerMove={(event) => {
        if (!drag) return;
        const to = toDiagram(event);
        setDrag((was) => was && { ...was, to });
      }}
      onPointerUp={() => {
        if (drag) onCrop(drag.from, drag.to);
        setDrag(null);
      }}
      onPointerCancel={() => setDrag(null)}
    >
      {shown && (
        <span
          aria-hidden
          className="pointer-events-none absolute border border-dashed border-[var(--accent)]"
          style={{ left: left + shown.x * zoom, top: top + shown.y * zoom, width: shown.w * zoom, height: shown.h * zoom }}
        />
      )}
    </div>
  );
}

/** Where the side panel of the slide view is kept shown or hidden between visits. */
const SIDE_KEY = 'cardinal/slides-panel';

/**
 * The slide view of a presentation being edited: the toolbar row, the filmstrip, the stage and the side panel with
 * the inspector, in the rows and columns of the reader's grid. `onChange` asks the view to read the deck again,
 * laying the slides out anew with `laidOut`.
 */
export function SlideEditor({
  deck,
  state,
  onChange,
  onSay,
  onScale,
  failure,
}: {
  deck: Deck;
  state: DeckState;
  onChange: (laidOut: boolean) => void;
  onSay: (text: string) => void;
  /** Told the zoom the slide is drawn at, for the status bar. */
  onScale: (scale: number) => void;
  failure: string;
}) {
  const stage = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const [editing, setEditing] = useState<Target | null>(null);
  const [selection, setSelection] = useState<Selection | null>(null);
  const [side, setSide] = useState(() => localStorage.getItem(SIDE_KEY) === 'shown');
  const showSide = (shown: boolean) => {
    setSide(shown);
    localStorage.setItem(SIDE_KEY, shown ? 'shown' : 'hidden');
  };
  useEffect(() => {
    const target = stage.current;
    if (!target) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setSize({ w: entry.contentRect.width, h: entry.contentRect.height });
    });
    observer.observe(target);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    setEditing(null);
    setSelection(null);
  }, [state.selected]);
  const sheets = useMemo(
    () => Array.from({ length: state.slides }, (_, i) => JSON.parse(deck.sheet(i, false)) as Sheet | null).filter((sheet): sheet is Sheet => sheet !== null),
    [deck, state],
  );
  const shown = useMemo(() => JSON.parse(deck.sheet(state.selected, true)) as Sheet | null, [deck, state]);
  const [slideW, slideH] = state.size;
  // The slide fills the stage but for its margin and the notes under it (slides/stage.rs `stage_scale`).
  const scale = size.w > 0 ? Math.min(Math.max(Math.min((size.w - 2 * STAGE_PAD) / slideW, (size.h - 2 * STAGE_PAD - NOTES_H) / slideH), 0.1), 2) : 0.5;
  useEffect(() => onScale(scale), [scale]);
  const done = () => {
    setEditing(null);
    deck.commit();
    onChange(true);
  };
  const title = shown?.title;
  const gap = BODY_PX * 0.5 * scale;
  const columnType: CSSProperties = { fontFamily: "'Inter', sans-serif", fontSize: BODY_PX * scale, lineHeight: `${BODY_PX * scale * 1.35 + gap}px`, marginTop: -gap / 2, color: shown?.look?.ink };
  return (
    <>
      <SlideToolbar deck={deck} state={state} scale={scale} selection={selection} sideShown={side} onShowSide={() => showSide(true)} onChange={onChange} />
      <div className={cn('row-start-3 grid min-h-0 grid-cols-[196px_minmax(0,1fr)]', side ? 'col-start-1' : 'col-span-2 col-start-1')}>
        <Filmstrip deck={deck} sheets={sheets} state={state} onChange={onChange} />
        <div
          ref={stage}
          className="relative min-h-0 overflow-hidden bg-recessed"
          onPointerDown={(event) => {
            if (event.target === event.currentTarget && editing) (document.activeElement as HTMLElement | null)?.blur();
          }}
        >
          {shown && (
            <div className="flex size-full flex-col items-center gap-4" style={{ padding: STAGE_PAD }}>
              <div className="relative flex-none shadow-[0_0_0_1px_var(--hairline)]">
                <SlideSheet sheet={shown} scale={scale} editor hidden={editing}>
                  {title && (
                    <RegionBox
                      target="title"
                      bounds={title.bounds}
                      scale={scale}
                      text={state.title}
                      label={tr('slides.title')}
                      editing={editing === 'title'}
                      onEdit={() => setEditing('title')}
                      onWrite={(text) => deck.write('title', text)}
                      onSelect={setSelection}
                      onDone={done}
                      type={{ fontFamily: "'Geist', 'Inter', sans-serif", fontWeight: 600, fontSize: title.size * scale, lineHeight: `${title.size * scale * 1.15}px`, color: shown.look?.ink }}
                    />
                  )}
                  {state.columns.map((column) => (
                    <RegionBox
                      key={column.region}
                      target={column.region}
                      bounds={column.bounds}
                      scale={scale}
                      text={column.text}
                      label={tr('slides.text')}
                      editing={editing === column.region}
                      onEdit={() => setEditing(column.region)}
                      onWrite={(text) => deck.write(column.region, text)}
                      onSelect={setSelection}
                      onDone={done}
                      type={columnType}
                    />
                  ))}
                  {shown.diagram?.cropping && shown.diagram.frame && (
                    <Cropper
                      bounds={shown.diagram.bounds}
                      frame={shown.diagram.frame}
                      area={shown.diagram.area}
                      scale={scale}
                      onCrop={(from, to) => {
                        if (deck.crop(from[0], from[1], to[0], to[1])) onChange(true);
                      }}
                    />
                  )}
                </SlideSheet>
              </div>
              <div className="flex flex-col gap-2" style={{ width: slideW * scale }}>
                <span className="text-[12.5px] leading-4 text-muted-foreground">{tr('slides.notes_of', { n: state.selected + 1 })}</span>
                <NotesBox deck={deck} text={state.notes} rows={4} className="min-h-[88px] rounded-[7px] border border-[var(--hairline)] bg-panel p-3 text-[13px] leading-5 text-foreground" onDone={() => onChange(false)} />
              </div>
            </div>
          )}
          {failure && (
            <p role="alert" className="absolute inset-0 m-0 grid place-items-center text-muted-foreground">
              {failure}
            </p>
          )}
        </div>
      </div>
      {side && (
        <div className="col-start-2 row-span-2 row-start-2 flex min-h-0">
          <Inspector deck={deck} state={state} onChange={onChange} onSay={onSay} />
          <div className="flex w-10 flex-none flex-col items-center gap-1 border-l border-[var(--hairline)] bg-[var(--panel)] py-1">
            <RailButton label={tr('side.properties')} icon={paperIcons.sliders} pressed onClick={() => showSide(false)} />
            <span className="flex-1" />
            <RailButton label={tr('side.hide_panel')} icon={paperIcons.panelClose} onClick={() => showSide(false)} />
          </div>
        </div>
      )}
    </>
  );
}
