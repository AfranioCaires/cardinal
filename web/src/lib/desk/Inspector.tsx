import { useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import type { DiagramProps, Palettes, Properties as Props, Sections } from '../board/editor';
import { Swatch } from './FormatBar';
import { deskIcons } from './icons';

// The desktop inspector's Properties panel (crates/cardinal/src/inspector) over the core's properties: a label
// column and a control column, every change landing at once.

const FIELD =
  'w-full min-w-0 rounded-[5px] border border-[var(--hairline-strong)] bg-[var(--chrome)] px-2 text-[13px] leading-5 text-foreground outline-none transition-colors duration-[120ms] placeholder:text-faint hover:border-[var(--border-hover)] focus-visible:border-[var(--accent)] focus-visible:shadow-[0_0_0_3px_var(--accent-wash)]';
const STEP = 'grid size-7 place-items-center rounded-[5px] text-muted-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)] hover:text-foreground aria-pressed:bg-[var(--accent-wash)] aria-pressed:text-[var(--accent-text)]';
const QUIET = 'h-[26px] rounded-[5px] px-2 text-[13px] text-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)]';
const SEGMENTS = 'h-[26px] w-auto gap-0.5 rounded-[6px] border border-[var(--hairline)] bg-[var(--chrome)] p-0.5';
const SEGMENT = 'h-5 flex-none rounded-[4px] px-2 text-xs data-[state=on]:bg-[var(--raised)]';

type OnSet = (name: string, value: string) => void;

function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2 border-b border-[var(--hairline)] px-3 py-3 last:border-b-0">
      {title && <h3 className="m-0 text-xs leading-4 font-semibold text-muted-foreground">{title}</h3>}
      {children}
    </section>
  );
}

function Row({ label, top = false, children }: { label: string; top?: boolean; children: ReactNode }) {
  return (
    <div className={cn('grid grid-cols-[88px_minmax(0,1fr)] gap-2', top ? 'items-start' : 'items-center')}>
      <span className={cn('text-xs leading-4 text-muted-foreground', top && 'pt-1.5')}>{label}</span>
      <div className="flex min-w-0 flex-wrap items-center gap-1">{children}</div>
    </div>
  );
}

/** A text the person types, kept as typed while it has the focus so the element's own text does not overwrite it. */
function Text({ name, value, lines = 1, placeholder, mono = false, onSet }: { name: string; value: string; lines?: number; placeholder?: string; mono?: boolean; onSet: OnSet }) {
  const [typing, setTyping] = useState<string | null>(null);
  const common = {
    value: typing ?? value,
    placeholder,
    onFocus: () => setTyping(value),
    onBlur: () => setTyping(null),
  };
  if (lines > 1) {
    return (
      <textarea
        {...common}
        rows={lines}
        className={cn(FIELD, 'resize-none py-1')}
        onChange={(event) => {
          setTyping(event.currentTarget.value);
          onSet(name, event.currentTarget.value);
        }}
      />
    );
  }
  return (
    <input
      {...common}
      className={cn(FIELD, 'h-[26px]', mono && 'font-mono')}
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
function Formatting({ sections, palettes, onSet }: { sections: Sections; palettes: Palettes; onSet: OnSet }) {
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
    <Group title={tr('inspector.format')}>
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
      <Row label={tr('inspector.format_color')}>
        <Swatch fill={null} on={look.color === null} label={tr('inspector.color_theme')} onPick={() => onSet('formatColor', 'default')} />
        {palettes.textColors.map((color) => (
          <Swatch key={color} fill={color} on={same(color)} label={color} onPick={() => onSet('formatColor', color)} />
        ))}
      </Row>
      <Row label={tr('inspector.format_highlight')}>
        <Swatch fill={null} on={false} label={tr('inspector.color_default')} onPick={() => onSet('highlight', 'none')} />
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
    </Group>
  );
}

/** One colour of the selection: its chip and hex, a picker, and a way back to the theme's. */
function ColorRow({ slot, onSet }: { slot: Sections['colors'][number]; onSet: OnSet }) {
  return (
    <Row label={slot.label}>
      <label className={cn(FIELD, 'relative flex h-[26px] flex-1 cursor-pointer items-center gap-2')}>
        <span className="size-3.5 flex-none rounded-[3px] shadow-[inset_0_0_0_1px_var(--swatch-edge)]" style={{ background: slot.shown }} />
        <span className={cn('font-mono text-xs', !slot.value && 'text-muted-foreground')}>{slot.value ? slot.value.toUpperCase() : tr('inspector.color_theme')}</span>
        <input
          type="color"
          aria-label={slot.label}
          className="absolute inset-0 cursor-pointer opacity-0"
          value={slot.shown.toLowerCase()}
          onChange={(event) => onSet(slot.name, event.currentTarget.value)}
        />
      </label>
      {slot.value && (
        <button className={STEP} aria-label={tr('inspector.color_default')} onClick={() => onSet(slot.name, 'default')}>
          <Icon svg={deskIcons.close} size={14} />
        </button>
      )}
    </Row>
  );
}

/** The panel when nothing is selected: the diagram's own properties. */
export function DiagramInspector({ diagram, onSet }: { diagram: DiagramProps; onSet: OnSet }) {
  return (
    <div className="flex flex-col">
      <Group title={diagram.title}>
        <Row label={tr('inspector.diagram_name')}>
          <Text name="diagramName" value={diagram.name} onSet={onSet} />
        </Row>
        <Row label={tr('inspector.authorship')}>
          <Text name="author" value={diagram.author} onSet={onSet} />
        </Row>
        {diagram.notations.length > 1 && (
          <Row label={tr('inspector.notation')}>
            <Segmented name="notation" labels={diagram.notations} chosen={diagram.notation} onSet={onSet} />
          </Row>
        )}
        {diagram.sketch !== null && (
          <Row label={tr('inspector.stroke_style')}>
            <Segmented name="sketch" labels={[tr('inspector.stroke_precise'), 'Excalidraw']} chosen={diagram.sketch ? 1 : 0} onSet={(name, value) => onSet(name, String(value === '1'))} />
          </Row>
        )}
        {diagram.treeDown !== null && (
          <Row label={tr('inspector.tree_direction')}>
            <Segmented name="treeDown" labels={[tr('inspector.tree_right'), tr('inspector.tree_down')]} chosen={diagram.treeDown ? 1 : 0} onSet={(name, value) => onSet(name, String(value === '1'))} />
          </Row>
        )}
        {diagram.yourdon !== null && (
          <Row label={tr('inspector.notation')}>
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
            <Text name="sqlPrefix" value={diagram.sql[1]} mono onSet={onSet} />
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
            <div key={label} className="flex h-6 items-center justify-between text-[13px]">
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
}: {
  props: Props;
  sections: Sections | null;
  palettes: Palettes;
  onSet: OnSet;
  onCommand: (name: string, arg?: string) => void;
}) {
  const dashes = [tr('phone.dash_solid'), tr('phone.dash_dashed'), tr('phone.dash_dotted')];
  const heads = [tr('phone.arrows_none'), tr('phone.arrows_start'), tr('phone.arrows_end'), tr('phone.arrows_both')];
  const courses = [tr('inspector.sketch.arrow_sharp'), tr('inspector.sketch.arrow_curved'), tr('inspector.sketch.arrow_elbow')];
  const one = props.count === 1;
  const line = props.course !== undefined;

  return (
    <div className="flex flex-col">
      <Group title={props.heading ?? props.kind ?? ''}>
        {props.text !== null && (
          <Row label={props.heading === tr('core.element_kind.text') ? tr('inspector.text') : tr('inspector.name')}>
            <Text name="text" value={props.text} lines={Math.min(props.text.split('\n').length, 6)} onSet={onSet} />
          </Row>
        )}
        {props.rotation !== null && (
          <Row label={tr('inspector.rotation')}>
            <label className="relative flex w-16 items-center">
              <input
                inputMode="decimal"
                key={props.rotation}
                defaultValue={String(Math.round(props.rotation * 10) / 10)}
                className={cn(FIELD, 'h-[26px] pr-4 text-center font-mono text-xs')}
                onBlur={(event) => onSet('rotation', event.currentTarget.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') event.currentTarget.blur();
                }}
              />
              <span className="absolute right-2 font-mono text-xs text-faint">°</span>
            </label>
            <button className={STEP} aria-label={tr('inspector.rotation_tip_left')} onClick={() => onSet('rotation', String((props.rotation ?? 0) - 90))}>
              <Icon svg={deskIcons.rotate} size={14} className="-scale-x-100" />
            </button>
            <button className={STEP} aria-label={tr('inspector.rotation_tip_right')} onClick={() => onSet('rotation', String((props.rotation ?? 0) + 90))}>
              <Icon svg={deskIcons.rotate} size={14} />
            </button>
            <button className={STEP} aria-label={tr('inspector.rotation_reset')} onClick={() => onSet('rotation', '0')}>
              <Icon svg={deskIcons.straighten} size={14} />
            </button>
          </Row>
        )}
      </Group>

      {sections && <Formatting sections={sections} palettes={palettes} onSet={onSet} />}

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

      {one && !line && (props.dictionary !== null || props.notes !== null) && (
        <Group>
          {props.dictionary !== null && (
            <Row label={tr('inspector.data_dictionary')} top>
              <Text name="dictionary" value={props.dictionary} lines={3} onSet={onSet} />
            </Row>
          )}
          {props.notes !== null && (
            <Row label={tr('inspector.notes')} top>
              <Text name="notes" value={props.notes} lines={3} onSet={onSet} />
            </Row>
          )}
        </Group>
      )}

      {sections && sections.linked.length > 0 && (
        <Group title={tr('inspector.linked_to')}>
          {sections.linked.map((linked) => (
            <button key={linked.id} className={cn(QUIET, '-mx-2 flex h-7 items-center truncate text-left')} onClick={() => onCommand('select', String(linked.id))}>
              <span className="truncate">{linked.label}</span>
            </button>
          ))}
        </Group>
      )}

      {sections && sections.container !== null && (
        <Group>
          <label className="flex h-7 items-center justify-between text-[13px]">
            {tr('inspector.container')}
            <Switch checked={sections.container} onCheckedChange={(on) => onSet('container', String(on))} />
          </label>
        </Group>
      )}

      {one && props.link !== null && sections && (
        <Group>
          <Row label={tr('inspector.link')}>
            <div className="flex min-w-0 flex-1 items-center gap-1">
              <Text name="link" value={props.link} placeholder="https://" onSet={onSet} />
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
            <ColorRow key={slot.name} slot={slot} onSet={onSet} />
          ))}
          <button className={cn(QUIET, 'self-start')} onClick={() => onSet('look', 'none')}>
            {tr('inspector.color_reset')}
          </button>
        </Group>
      )}

      {!one && (
        <Group>
          <div className="flex flex-wrap gap-1">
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
