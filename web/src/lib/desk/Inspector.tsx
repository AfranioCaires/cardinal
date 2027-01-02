import { useState, type ReactNode } from 'react';
import { FitIcon as Icon } from './FitIcon';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import type { DiagramProps, Fields, Palettes, Properties as Props, Sections } from '../board/editor';
import { Swatch } from './FormatBar';
import { deskIcons } from './icons';
import chevron from '../../../../crates/cardinal/assets/ui-icons/chevron-down.svg?raw';

// The desktop inspector's Properties panel (crates/cardinal/src/inspector) over the core's properties: a label
// column and a control column, every change landing at once.

export const FIELD =
  'w-full min-w-0 rounded-md border border-input bg-background px-2 text-[12.5px] leading-5 text-foreground outline-none transition-colors duration-[120ms] placeholder:text-faint hover:border-[var(--border-hover)] focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]';
export const STEP =
  'grid size-7 flex-none place-items-center rounded-md text-foreground transition-colors duration-[120ms] hover:bg-accent aria-pressed:bg-recessed';
export const QUIET =
  'h-7 rounded-md border border-input bg-[var(--raised)] px-3 text-[12.5px] font-medium text-foreground transition-colors duration-[120ms] hover:bg-accent';
export const DANGER =
  'h-7 rounded-md bg-[var(--danger)] px-3 text-[12.5px] font-medium text-white transition-colors duration-[120ms] hover:bg-[color-mix(in_srgb,var(--danger)_92%,black)] dark:text-[#0a0a0a]';
export const SEGMENTS = 'h-7 w-auto gap-0.5 rounded-md border border-border bg-background p-[2px]';
export const SEGMENT = 'h-[22px] flex-none rounded-sm px-2 text-xs font-medium';

type OnSet = (name: string, value: string) => void;

/** A titled part of the panel; the desktop's inspector is one column, its parts set apart by their headings. */
function Group({ title, lead = 'pt-3', children }: { title?: string; lead?: string; children: ReactNode }) {
  return (
    <section className="flex flex-col">
      {title && <h3 className={cn('m-0 pb-1 text-[11.5px] leading-4 font-semibold text-muted-foreground', lead)}>{title}</h3>}
      {children}
    </section>
  );
}

function Title({ children }: { children: ReactNode }) {
  return <h2 className="m-0 pt-[7px] pb-[9px] text-[12.5px] leading-4 font-semibold text-foreground">{children}</h2>;
}

/** The caption of the one element's text, by how the core says it is edited. */
const NAMING: Record<string, string> = { label: 'inspector.line_label', text: 'inspector.text', name: 'inspector.name' };

/**
 * A labelled row of the sheet: the caption in the 84 px column, level with a one-line control, or with `top` level
 * with the first line of a taller one. With `fit`, a control too wide for the room beside the label goes under it whole.
 */
function Row({ label, top = false, tight = false, fit = false, children }: { label: string; top?: boolean; tight?: boolean; fit?: boolean; children: ReactNode }) {
  return (
    <div className={cn('flex w-full items-start gap-x-2 pb-1', fit && 'flex-wrap gap-y-1')}>
      <span className={cn('flex min-h-7 w-[84px] flex-none items-center text-[11.5px] text-muted-foreground', top ? 'pt-px leading-[19px]' : 'leading-4')}>{label}</span>
      <div className={cn('flex min-h-7 flex-1 items-center gap-1', tight ? 'flex-nowrap' : 'flex-wrap', fit ? 'min-w-fit' : 'min-w-0')}>{children}</div>
    </div>
  );
}

/** A text the person types, kept as typed while it has the focus so the element's own text does not overwrite it. */
function Text({ name, value, lines = 1, tall = false, placeholder, mono = false, onSet }: { name: string; value: string; lines?: number; tall?: boolean; placeholder?: string; mono?: boolean; onSet: OnSet }) {
  const [typing, setTyping] = useState<string | null>(null);
  const common = {
    value: typing ?? value,
    placeholder,
    onFocus: () => setTyping(value),
    onBlur: () => setTyping(null),
  };
  if (lines > 1 || tall) {
    // The placeholder stays on one line, cut at the field's edge, as the desktop's field draws it.
    return (
      <div className="relative flex min-w-0 flex-1">
        <textarea
          {...common}
          rows={tall ? undefined : lines}
          className={cn(FIELD, 'resize-none pt-px pb-[9px] placeholder:text-transparent', tall && 'h-40', mono && 'font-mono')}
          onChange={(event) => {
            setTyping(event.currentTarget.value);
            onSet(name, event.currentTarget.value);
          }}
        />
        {placeholder && !common.value && (
          <span aria-hidden="true" className="pointer-events-none absolute inset-x-px top-px overflow-hidden px-2 pt-px text-[12.5px] leading-5 whitespace-nowrap text-faint">
            {placeholder}
          </span>
        )}
      </div>
    );
  }
  return (
    <input
      {...common}
      className={cn(FIELD, 'h-7', mono && 'font-mono')}
      onChange={(event) => {
        setTyping(event.currentTarget.value);
        onSet(name, event.currentTarget.value);
      }}
    />
  );
}

function Choice({ name, labels, chosen, onSet }: { name: string; labels: string[]; chosen: number | null | undefined; onSet: OnSet }) {
  return (
    <Select value={chosen === null || chosen === undefined ? '' : String(chosen)} onValueChange={(value) => onSet(name, value)}>
      <SelectTrigger aria-label={name}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {labels.map((label, i) => (
          <SelectItem key={`${i}-${label}`} value={String(i)}>
            <span className="truncate whitespace-pre">{label}</span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function Segmented({ name, labels, chosen, onSet }: { name: string; labels: string[]; chosen: number; onSet: (name: string, value: string) => void }) {
  return (
    <ToggleGroup type="single" className={SEGMENTS} value={String(chosen)} onValueChange={(value) => value && onSet(name, value)}>
      {labels.map((label, i) => (
        <ToggleGroupItem key={label} value={String(i)} className={SEGMENT}>
          {label}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

/** The text's formatting rows: style, colour, highlight, size and alignment. */
function Formatting({ sections, palettes, onSet, children }: { sections: Sections; palettes: Palettes; onSet: OnSet; children?: ReactNode }) {
  const look = sections.look;
  if (!look) return null;
  const flags = [
    ['bold', deskIcons.bold],
    ['italic', deskIcons.italic],
    ['underline', deskIcons.underline],
    ['strike', deskIcons.strike],
  ] as const;
  const same = (color: string | null) => (color ?? '').toLowerCase() === (look.color ?? '').toLowerCase();
  return (
    <Group title={tr('inspector.format')} lead="pt-[15px]">
      <Row label={tr('inspector.format_style')}>
        {flags.map(([name, svg]) => (
          <button key={name} className={STEP} aria-label={tr(`canvas.format.${name}`)} aria-pressed={look[name]} onClick={() => onSet(name, '')}>
            <Icon svg={svg} size={15} />
          </button>
        ))}
        <button className={STEP} aria-label={tr('canvas.format.clear')} onClick={() => onSet('clear', '')}>
          <Icon svg={deskIcons.clearFormat} size={15} />
        </button>
      </Row>
      <Row label={tr('inspector.format_color')} tight>
        <Swatch fill={null} on={look.color === null} label={tr('inspector.color_theme')} onPick={() => onSet('formatColor', 'default')} />
        {palettes.textColors.map((color) => (
          <Swatch key={color} fill={color} on={same(color)} label={color} onPick={() => onSet('formatColor', color)} />
        ))}
      </Row>
      <Row label={tr('inspector.format_highlight')} tight>
        <Swatch fill={null} on label={tr('inspector.color_default')} onPick={() => onSet('highlight', 'none')} />
        {palettes.highlights.map((color) => (
          <Swatch key={color} fill={color} on={false} label={color} onPick={() => onSet('highlight', color)} />
        ))}
      </Row>
      <Row label={tr('inspector.format_size')}>
        <button className={STEP} aria-label={tr('canvas.format.smaller')} onClick={() => onSet('formatSize', 'down')}>
          <Icon svg={deskIcons.smaller} size={15} />
        </button>
        <span className="w-8 text-center font-mono text-xs">{String(Math.round(look.size * 10) / 10)}</span>
        <button className={STEP} aria-label={tr('canvas.format.bigger')} onClick={() => onSet('formatSize', 'up')}>
          <Icon svg={deskIcons.bigger} size={15} />
        </button>
      </Row>
      {look.alignable && (
        <Row label={tr('inspector.format_align')}>
          {(['align_left', 'align_center', 'align_right'] as const).map((key, i) => (
            <button key={key} className={STEP} aria-label={tr(`canvas.format.${key}`)} aria-pressed={look.align === i} onClick={() => onSet('formatAlign', String(i))}>
              <Icon svg={deskIcons.aligns[i] ?? ''} size={15} />
            </button>
          ))}
          <button className={STEP} aria-label={tr('canvas.format.wrap')} aria-pressed={look.wrap} onClick={() => onSet('wrap', String(!look.wrap))}>
            <Icon svg={deskIcons.wrap} size={15} />
          </button>
        </Row>
      )}
      {children}
    </Group>
  );
}

/** One colour of the selection: its chip and hex, the palette and any other colour in a popover, and a way back to
 * the theme's. */
function ColorRow({ slot, colors, onSet }: { slot: Sections['colors'][number]; colors: string[]; onSet: OnSet }) {
  const same = (color: string) => color.toLowerCase() === (slot.value ?? '').toLowerCase();
  return (
    <Row label={slot.label}>
      <Popover>
        <PopoverTrigger asChild>
          <button aria-label={slot.label} className={cn(FIELD, 'flex h-6 flex-1 items-center gap-1.5 text-left text-xs')}>
            <span className="size-3 flex-none rounded-[3px] shadow-[inset_0_0_0_1px_var(--swatch-edge)]" style={{ background: slot.shown }} />
            <span className="min-w-0 flex-1 truncate">{slot.shown.toUpperCase()}</span>
            <Icon svg={chevron} size={14} className="text-muted-foreground" />
          </button>
        </PopoverTrigger>
        <PopoverContent className="flex w-[216px] flex-col gap-2 p-2">
          <div className="flex flex-wrap gap-0.5">
            <Swatch fill={null} on={slot.value === null} label={tr('inspector.color_theme')} onPick={() => onSet(slot.name, 'default')} />
            {colors.map((color) => (
              <Swatch key={color} fill={color} on={same(color)} label={color} onPick={() => onSet(slot.name, color)} />
            ))}
          </div>
          <label className={cn(FIELD, 'relative flex h-7 cursor-pointer items-center gap-2')}>
            <span className="size-3.5 flex-none rounded-[4px] shadow-[inset_0_0_0_1px_var(--swatch-edge)]" style={{ background: slot.shown }} />
            <span className="font-mono text-xs">{slot.shown.toUpperCase()}</span>
            <input
              type="color"
              aria-label={slot.label}
              className="absolute inset-0 cursor-pointer opacity-0"
              value={slot.shown.slice(0, 7).toLowerCase()}
              onChange={(event) => onSet(slot.name, event.currentTarget.value)}
            />
          </label>
        </PopoverContent>
      </Popover>
      {slot.value && (
        <button className={STEP} aria-label={tr('inspector.color_default')} onClick={() => onSet(slot.name, 'default')}>
          <Icon svg={deskIcons.close} size={14} />
        </button>
      )}
    </Row>
  );
}

type OnField = (op: string, value?: string) => void;

/** A caption and its switch on one line, as the desktop's field toggles. */
function Toggle({ label, on, onFlip }: { label: string; on: boolean; onFlip: (on: boolean) => void }) {
  return (
    <label className="flex min-h-7 items-center justify-between pb-1 text-[11.5px] leading-4 text-muted-foreground">
      {label}
      <Switch checked={on} onCheckedChange={onFlip} />
    </label>
  );
}

/** The selected table's fields, as the desktop's (crates/cardinal/src/inspector/fields.rs): the list, and below it
 * the editor of the picked field. */
function FieldList({ fields, onField }: { fields: Fields; onField: OnField }) {
  const count = fields.rows.length;
  const picked = fields.picked;
  const write = (name: string, value: string) => onField(name, value);
  return (
    <section className="flex flex-col">
      <div className="flex items-center justify-between">
        <h3 className="m-0 pt-3 pb-1 text-[11.5px] leading-4 font-semibold text-muted-foreground">{tr('inspector.fields_n', { n: count })}</h3>
        <div className="flex gap-1">
          {!fields.documents && (
            <button className={QUIET} onClick={() => onField('addKey')}>
              {tr('inspector.add_key_btn')}
            </button>
          )}
          <button className={QUIET} onClick={() => onField('add')}>
            {tr('inspector.add_field_btn')}
          </button>
        </div>
      </div>
      <div className="flex flex-col overflow-hidden rounded-[7px] border border-[var(--hairline)] bg-[var(--raised)]">
        {count === 0 && <div className="p-3 text-[12.5px] leading-5 text-muted-foreground">{tr('inspector.no_fields')}</div>}
        {fields.rows.map((row, i) => (
          <button
            key={i}
            aria-label={`${row.name || '—'}, ${row.dataType}`}
            aria-pressed={picked === i}
            className={cn(
              'flex h-7 w-full flex-none items-center gap-2 pr-2.5 text-[12.5px] text-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)]',
              i > 0 && 'border-t border-[var(--hairline)]',
              picked === i && 'bg-[var(--selected)] hover:bg-[var(--selected)]',
            )}
            style={{ paddingLeft: 10 + row.depth * 16 }}
            onClick={() => onField('pick', String(i))}
          >
            <span className={cn('w-[34px] flex-none text-left font-mono text-[11px]', row.key ? 'text-foreground' : 'text-muted-foreground')}>{row.tag}</span>
            <span className="min-w-0 flex-1 truncate text-left">{row.name || '—'}</span>
            <span className="max-w-[110px] flex-none truncate font-mono text-[11px] text-muted-foreground">{row.dataType}</span>
          </button>
        ))}
      </div>
      {picked !== null && (
        <>
          <h3 className="m-0 pt-3 pb-1 text-[11.5px] leading-4 font-semibold text-muted-foreground">{tr('inspector.selected_field')}</h3>
          <Row label={tr('inspector.name')}>
            <Text key={`name-${picked}`} name="name" value={fields.name} onSet={write} />
          </Row>
          <Row label={tr('inspector.type')}>
            <Text key={`type-${picked}`} name="type" value={fields.dataType} mono onSet={write} />
          </Row>
          {!fields.documents && (
            <>
              <Row label={tr('inspector.constraints')}>
                <Text key={`complement-${picked}`} name="complement" value={fields.complement} mono onSet={write} />
              </Row>
              <Toggle label={tr('inspector.primary_key')} on={fields.key} onFlip={(on) => onField('key', on ? 'on' : 'off')} />
              <Toggle label={tr('inspector.unique')} on={fields.unique} onFlip={(on) => onField('unique', on ? 'on' : 'off')} />
            </>
          )}
          <div className="flex flex-wrap gap-2 pt-2">
            <button className={cn(QUIET, 'disabled:opacity-45 disabled:hover:bg-[var(--raised)]')} disabled={picked === 0} onClick={() => onField('up')}>
              {tr('inspector.move_up')}
            </button>
            <button className={cn(QUIET, 'disabled:opacity-45 disabled:hover:bg-[var(--raised)]')} disabled={picked + 1 >= count} onClick={() => onField('down')}>
              {tr('inspector.move_down')}
            </button>
            <span className="flex-1" />
            <button className={DANGER} onClick={() => onField('delete')}>
              {tr('inspector.delete_field')}
            </button>
          </div>
          <div className="pt-3">
            <Row label={tr('inspector.data_dictionary')} top>
              <Text key={`dictionary-${picked}`} name="dictionary" value={fields.dictionary} lines={3} placeholder={tr('inspector.ph.dict')} onSet={write} />
            </Row>
          </div>
        </>
      )}
    </section>
  );
}

/** The panel when nothing is selected: the diagram's own properties. */
export function DiagramInspector({ diagram, onSet }: { diagram: DiagramProps; onSet: OnSet }) {
  return (
    <div className="flex flex-col px-3 pt-3 pb-4">
      <Title>{diagram.title}</Title>
      <Group>
        <Row label={tr('inspector.diagram_name')}>
          <Text name="diagramName" value={diagram.name} onSet={onSet} />
        </Row>
        <Row label={tr('inspector.authorship')}>
          <Text name="author" value={diagram.author} placeholder={tr('inspector.ph.author')} onSet={onSet} />
        </Row>
        {diagram.notations.length > 1 && (
          <Row label={tr('inspector.notation')} fit>
            <Segmented name="notation" labels={diagram.notations} chosen={diagram.notation} onSet={onSet} />
          </Row>
        )}
        {diagram.sketch !== null && (
          <Row label={tr('inspector.stroke_style')} fit>
            <Segmented name="sketch" labels={[tr('inspector.stroke_precise'), 'Excalidraw']} chosen={diagram.sketch ? 1 : 0} onSet={(name, value) => onSet(name, String(value === '1'))} />
          </Row>
        )}
        {diagram.treeDown !== null && (
          <Row label={tr('inspector.tree_direction')} fit>
            <Segmented name="treeDown" labels={[tr('inspector.tree_right'), tr('inspector.tree_down')]} chosen={diagram.treeDown ? 1 : 0} onSet={(name, value) => onSet(name, String(value === '1'))} />
          </Row>
        )}
        {diagram.mindRight !== null && (
          <Row label={tr('inspector.mind_layout')} fit>
            <Segmented name="mindRight" labels={[tr('inspector.mind_both'), tr('inspector.mind_right')]} chosen={diagram.mindRight ? 1 : 0} onSet={(name, value) => onSet(name, String(value === '1'))} />
          </Row>
        )}
        {diagram.manual !== null && (
          <Row label={tr('inspector.layout_mode')} fit>
            <Segmented name="manualLayout" labels={[tr('inspector.layout_auto'), tr('inspector.layout_manual')]} chosen={diagram.manual ? 1 : 0} onSet={(name, value) => onSet(name, String(value === '1'))} />
          </Row>
        )}
        {diagram.yourdon !== null && (
          <Row label={tr('inspector.notation')} fit>
            <Segmented name="yourdon" labels={[tr('core.dfd.gane_sarson'), tr('core.dfd.yourdon')]} chosen={diagram.yourdon ? 1 : 0} onSet={(name, value) => onSet(name, String(value === '1'))} />
          </Row>
        )}
      </Group>
      {diagram.sql && (
        <Group title={tr('inspector.sql_generation')}>
          <Row label={tr('inspector.command_separator')}>
            <Text name="sqlSeparator" value={diagram.sql[0]} mono onSet={onSet} />
          </Row>
          <Row label={tr('inspector.name_prefix')}>
            <Text name="sqlPrefix" value={diagram.sql[1]} mono placeholder={tr('inspector.ph.sql_prefix')} onSet={onSet} />
          </Row>
        </Group>
      )}
      <Group>
        <Row label={tr('inspector.notes')} top>
          <Text name="diagramNotes" value={diagram.notes} lines={3} onSet={onSet} />
        </Row>
      </Group>
      {diagram.content.length > 0 && (
        <Group title={tr('inspector.content')}>
          {diagram.content.map(([label, count]) => (
            <div key={label} className="flex h-6 items-center justify-between text-[12.5px]">
              <span>{label}</span>
              <span className="font-mono text-muted-foreground">{count}</span>
            </div>
          ))}
        </Group>
      )}
    </div>
  );
}

export function Inspector({
  props,
  sections,
  palettes,
  onSet,
  onCommand,
  onField,
}: {
  props: Props;
  sections: Sections | null;
  palettes: Palettes;
  onSet: OnSet;
  onCommand: (name: string, arg?: string) => void;
  onField: OnField;
}) {
  const dashes = [tr('phone.dash_solid'), tr('phone.dash_dashed'), tr('phone.dash_dotted')];
  const heads = [tr('phone.arrows_none'), tr('phone.arrows_start'), tr('phone.arrows_end'), tr('phone.arrows_both')];
  const courses = [tr('inspector.sketch.arrow_sharp'), tr('inspector.sketch.arrow_curved'), tr('inspector.sketch.arrow_elbow')];
  const one = props.count === 1;
  const line = props.course !== undefined;

  const rotation = props.rotation !== null && (
    <Row label={tr('inspector.rotation')}>
      <div className={cn(FIELD, 'flex h-7 w-24 flex-none items-center px-0')}>
        <button className="grid h-full w-6 place-items-center text-muted-foreground hover:text-foreground" aria-label="−1°" onClick={() => onSet('rotation', String((props.rotation ?? 0) - 1))}>
          <Icon svg={deskIcons.minus} size={12} />
        </button>
        <input
          inputMode="decimal"
          key={props.rotation}
          aria-label={tr('inspector.rotation')}
          defaultValue={String(Math.round(props.rotation * 10) / 10)}
          className="w-0 min-w-0 flex-1 bg-transparent text-center font-mono text-xs outline-none"
          onBlur={(event) => onSet('rotation', event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') event.currentTarget.blur();
          }}
        />
        <span className="font-mono text-xs text-faint">°</span>
        <button className="grid h-full w-6 place-items-center text-muted-foreground hover:text-foreground" aria-label="+1°" onClick={() => onSet('rotation', String((props.rotation ?? 0) + 1))}>
          <Icon svg={deskIcons.plus} size={12} />
        </button>
      </div>
      <button className={STEP} aria-label={tr('inspector.rotation_tip_left')} onClick={() => onSet('rotation', String((props.rotation ?? 0) - 90))}>
        <Icon svg={deskIcons.rotateLeft} size={14} />
      </button>
      <button className={STEP} aria-label={tr('inspector.rotation_tip_right')} onClick={() => onSet('rotation', String((props.rotation ?? 0) + 90))}>
        <Icon svg={deskIcons.rotate} size={14} />
      </button>
      <button className={cn(STEP, 'disabled:opacity-40')} disabled={props.rotation === 0} aria-label={tr('inspector.rotation_reset')} onClick={() => onSet('rotation', '0')}>
        <Icon svg={deskIcons.upright} size={14} />
      </button>
    </Row>
  );
  const formats = Boolean(sections?.look);
  const fields = one ? sections?.fields ?? null : null;
  const fieldPicked = fields !== null && fields.picked !== null;

  return (
    <div className="flex flex-col px-3 pt-3 pb-4">
      <Title>{props.heading ?? props.kind ?? ''}</Title>
      {props.text !== null && props.naming === 'class' && (
        <Group title={tr('inspector.class_content')}>
          <Text name="text" value={props.text} tall mono onSet={onSet} />
        </Group>
      )}
      {props.text !== null && props.naming && props.naming !== 'class' && (
        <Row label={tr(NAMING[props.naming] ?? 'inspector.name')}>
          <Text name="text" value={props.text} lines={Math.min(props.text.split('\n').length, 6)} onSet={onSet} />
        </Row>
      )}
      {one && sections?.service && (
        <>
          <Row label={tr('inspector.service')}>
            <span className="text-[12.5px] text-muted-foreground">{sections.service.name}</span>
          </Row>
          <div className="flex flex-wrap gap-2 pb-2">
            <button className={QUIET} onClick={() => onCommand('servicePick')}>
              {tr('inspector.service_pick')}
            </button>
            {sections.service.bound && (
              <>
                <button className={QUIET} onClick={() => onCommand('serviceUnbind')}>
                  {tr('inspector.service_unbind')}
                </button>
                <button className={QUIET} onClick={() => onCommand('serviceAs', 'icon')}>
                  {tr('inspector.service_as_icon')}
                </button>
              </>
            )}
            {sections.service.card && (
              <button className={QUIET} onClick={() => onCommand('serviceAs', 'card')}>
                {tr('inspector.service_as_card')}
              </button>
            )}
          </div>
        </>
      )}
      {!formats && rotation}

      {sections && formats && (
        <Formatting sections={sections} palettes={palettes} onSet={onSet}>
          {rotation}
        </Formatting>
      )}

      {line && (
        <Group>
          <Row label={tr('phone.line')}>
            <Choice name="dash" labels={dashes} chosen={props.dash} onSet={onSet} />
          </Row>
          <Row label={tr('canvas.format.width')}>
            <Choice name="width" labels={props.widths} chosen={props.width} onSet={onSet} />
          </Row>
          {props.heads !== undefined && (
            <Row label={tr('phone.arrows')}>
              <Choice name="heads" labels={heads} chosen={props.heads} onSet={onSet} />
            </Row>
          )}
          <Row label={tr('inspector.line_path')}>
            <Choice name="course" labels={courses} chosen={props.course} onSet={onSet} />
          </Row>
        </Group>
      )}

      {fields && <FieldList fields={fields} onField={onField} />}

      {one && !line && !fieldPicked && (props.dictionary !== null || props.notes !== null) && (
        <div className="flex flex-col pt-3">
          {props.dictionary !== null && (
            <Row label={tr('inspector.data_dictionary')} top>
              <Text name="dictionary" value={props.dictionary} lines={3} placeholder={tr('inspector.ph.dict')} onSet={onSet} />
            </Row>
          )}
          {props.notes !== null && (
            <Row label={tr('inspector.notes')} top>
              <Text name="notes" value={props.notes} lines={3} onSet={onSet} />
            </Row>
          )}
        </div>
      )}

      {sections && sections.linked.length > 0 && (
        <Group title={tr('inspector.linked_to')}>
          {sections.linked.map((linked) => (
            <button key={linked.id} className="flex h-7 items-center truncate rounded-md px-0.5 text-left text-[12.5px] transition-colors duration-[120ms] hover:bg-accent" onClick={() => onCommand('select', String(linked.id))}>
              <span className="truncate">{linked.label}</span>
            </button>
          ))}
        </Group>
      )}

      {sections && sections.container !== null && (
        <Group>
          <label className="flex min-h-7 items-center justify-between pt-3 pb-1 text-[11.5px] text-muted-foreground">
            {tr('inspector.container')}
            <Switch checked={sections.container} onCheckedChange={(on) => onSet('container', String(on))} />
          </label>
        </Group>
      )}

      {one && props.link !== null && sections && (
        <Group>
          <Row label={tr('inspector.link')}>
            <div className="flex min-w-0 flex-1 items-center gap-1">
              <Text name="link" value={props.link} placeholder="https://..." onSet={onSet} />
              {props.link && (
                <button className={cn(QUIET, 'flex-none')} onClick={() => onCommand('openLink')}>
                  {tr('inspector.open_link')}
                </button>
              )}
            </div>
          </Row>
          <Row label={tr('inspector.link_to')}>
            <Choice name="linkTarget" labels={sections.linkTargets} chosen={sections.linkChosen} onSet={onSet} />
          </Row>
          {sections.linkParts.length > 0 && (
            <Row label={tr('inspector.link_element')}>
              <Choice name="linkPart" labels={sections.linkParts} chosen={sections.linkPart} onSet={onSet} />
            </Row>
          )}
        </Group>
      )}

      {sections && (
        <Group title={tr('inspector.colors')}>
          {sections.colors.map((slot) => (
            <ColorRow key={slot.name} slot={slot} colors={slot.name === 'fill' ? palettes.fills : palettes.inks} onSet={onSet} />
          ))}
          <button className={cn(QUIET, 'mt-1 w-full')} onClick={() => onSet('look', 'none')}>
            {tr('inspector.color_reset')}
          </button>
        </Group>
      )}

      {!one && (
        <div className="flex flex-col gap-2 pt-3">
          {(
            [
              ['inspector.align', ['left', 'centerX', 'right'], ['align_left', 'align_center', 'align_right']],
              ['', ['top', 'middle', 'bottom'], ['align_top', 'align_middle', 'align_bottom']],
            ] as const
          ).map(([title, names, labels]) => (
            <div key={names[0]} className="flex flex-col gap-2">
              {title && <span className="text-[11.5px] leading-4 text-muted-foreground">{tr(title)}</span>}
              <div className="flex gap-2">
                {names.map((name, i) => (
                  <button key={name} className={cn(QUIET, 'flex-1 px-2', props.count < 2 && 'opacity-45')} onClick={() => onCommand('arrange', name)}>
                    {tr(`inspector.${labels[i]}`)}
                  </button>
                ))}
              </div>
            </div>
          ))}
          <span className="pt-2 text-[11.5px] leading-4 text-muted-foreground">{tr('inspector.distribute')}</span>
          <div className="flex gap-2">
            {(['spreadX', 'spreadY'] as const).map((name) => (
              <button key={name} className={cn(QUIET, 'flex-1 px-2', props.count < 3 && 'opacity-45')} onClick={() => onCommand('arrange', name)}>
                {tr(name === 'spreadX' ? 'inspector.horizontal' : 'inspector.vertical')}
              </button>
            ))}
          </div>
        </div>
      )}

      {!one && (
        <Group>
          <div className="flex flex-wrap gap-2 pt-3">
            <button className={QUIET} onClick={() => onCommand('group')}>
              {tr('inspector.group')}
            </button>
            <button className={QUIET} onClick={() => onCommand('organize')}>
              {tr('inspector.arrange_these')}
            </button>
            <button className={QUIET} onClick={() => onCommand('newView')}>
              {tr('inspector.create_view')}
            </button>
          </div>
        </Group>
      )}
    </div>
  );
}
