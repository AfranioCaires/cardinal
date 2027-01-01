import { useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import type { Properties as Props, Swatch } from '../board/editor';
import { deskIcons } from './icons';

// The desktop inspector's Properties panel (crates/cardinal/src/inspector) over the core's properties: a label
// column and a control column, every change landing at once.

const FIELD =
  'w-full min-w-0 rounded-md border border-input bg-background px-2 text-[13px] leading-5 text-foreground outline-none transition-colors duration-[120ms] placeholder:text-faint hover:border-[var(--border-hover)] focus-visible:border-brand focus-visible:shadow-[0_0_0_3px_var(--accent-wash)]';
const STEP = 'grid size-7 place-items-center rounded-md text-muted-foreground transition-colors duration-[120ms] hover:bg-accent hover:text-foreground';

function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2 border-b border-border px-3 py-3 last:border-b-0">
      {title && <h3 className="m-0 text-xs leading-4 font-semibold text-muted-foreground">{title}</h3>}
      {children}
    </section>
  );
}

function Row({ label, top = false, children }: { label: string; top?: boolean; children: ReactNode }) {
  return (
    <div className={cn('grid grid-cols-[88px_minmax(0,1fr)] gap-2', top ? 'items-start' : 'items-center')}>
      <span className={cn('text-xs leading-4 text-muted-foreground', top && 'pt-1.5')}>{label}</span>
      <div className="flex min-w-0 items-center gap-1">{children}</div>
    </div>
  );
}

/** A text the person types, kept as typed while it has the focus so the element's own text does not overwrite it. */
function Text({ name, value, lines = 1, placeholder, onSet }: { name: string; value: string; lines?: number; placeholder?: string; onSet: (name: string, value: string) => void }) {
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
      className={cn(FIELD, 'h-7')}
      onChange={(event) => {
        setTyping(event.currentTarget.value);
        onSet(name, event.currentTarget.value);
      }}
    />
  );
}

function Chip({ color }: { color: string | null }) {
  return (
    <span
      className={cn(
        'size-3.5 flex-none rounded-[4px] shadow-[inset_0_0_0_1px_var(--swatch-edge)]',
        !color && 'bg-[linear-gradient(to_top_right,transparent_calc(50%-1px),var(--danger)_calc(50%-1px),var(--danger)_calc(50%+1px),transparent_calc(50%+1px))]',
      )}
      style={color ? { background: color } : undefined}
    />
  );
}

function Colors({ name, options, chosen, onSet }: { name: string; options: Swatch[]; chosen: string | null; onSet: (name: string, value: string) => void }) {
  const known = options.some((option) => option.value === chosen);
  return (
    <Select value={chosen ?? ''} onValueChange={(value) => onSet(name, value)}>
      <SelectTrigger aria-label={name}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {!known && chosen && (
          <SelectItem value={chosen}>
            <Chip color={chosen.startsWith('#') ? chosen : null} />
            <span className="font-mono">{chosen.toUpperCase()}</span>
          </SelectItem>
        )}
        {options.map((option) => (
          <SelectItem key={option.value} value={option.value}>
            <Chip color={option.color} />
            {option.name}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function Choice({ name, labels, chosen, onSet }: { name: string; labels: string[]; chosen: number | null | undefined; onSet: (name: string, value: string) => void }) {
  return (
    <Select value={chosen === null || chosen === undefined ? '' : String(chosen)} onValueChange={(value) => onSet(name, value)}>
      <SelectTrigger aria-label={name}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {labels.map((label, i) => (
          <SelectItem key={label} value={String(i)}>
            {label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

export function Inspector({ props, onSet }: { props: Props; onSet: (name: string, value: string) => void }) {
  const dashes = [tr('phone.dash_solid'), tr('phone.dash_dashed'), tr('phone.dash_dotted')];
  const heads = [tr('phone.arrows_none'), tr('phone.arrows_start'), tr('phone.arrows_end'), tr('phone.arrows_both')];
  const courses = [tr('inspector.sketch.arrow_sharp'), tr('inspector.sketch.arrow_curved'), tr('inspector.sketch.arrow_elbow')];
  const aligns = [tr('canvas.format.align_left'), tr('canvas.format.align_center'), tr('canvas.format.align_right')];
  const measures: [string, string][] = [
    ['x', tr('phone.x')],
    ['y', tr('phone.y')],
    ['w', tr('phone.w')],
    ['h', tr('phone.h')],
  ];
  const formatted = props.size !== null || props.align !== null || props.rotation !== null;

  return (
    <div className="flex flex-col">
      <Group title={props.heading ?? props.kind ?? ''}>
        {props.text !== null && (
          <Row label={tr('inspector.name')}>
            <Text name="text" value={props.text} lines={Math.min(props.text.split('\n').length, 6)} onSet={onSet} />
          </Row>
        )}
        {props.measures && (
          <div className="grid grid-cols-4 gap-1">
            {measures.map(([name, letter], i) => (
              <label key={name} className="relative flex items-center">
                <span className="absolute left-2 font-mono text-[11px] text-faint">{letter}</span>
                <input
                  inputMode="decimal"
                  defaultValue={props.measures?.[i]}
                  key={props.measures?.[i]}
                  className={cn(FIELD, 'h-7 pl-5 font-mono text-xs')}
                  onBlur={(event) => onSet(name, event.currentTarget.value)}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') event.currentTarget.blur();
                  }}
                />
              </label>
            ))}
          </div>
        )}
      </Group>

      {formatted && (
        <Group title={tr('inspector.format')}>
          {props.size !== null && (
            <Row label={tr('inspector.format_size')}>
              <button className={STEP} aria-label={tr('canvas.format.smaller')} onClick={() => onSet('size', 'down')}>
                <Icon svg={deskIcons.smaller} size={15} />
              </button>
              <span className="w-8 text-center font-mono text-xs">{String(props.size).replace('.', ',')}</span>
              <button className={STEP} aria-label={tr('canvas.format.bigger')} onClick={() => onSet('size', 'up')}>
                <Icon svg={deskIcons.bigger} size={15} />
              </button>
            </Row>
          )}
          {props.align !== null && (
            <Row label={tr('inspector.format_align')}>
              <ToggleGroup type="single" className="h-8 w-auto gap-0.5 p-0.5" value={String(props.align)} onValueChange={(value) => value && onSet('align', value)}>
                {aligns.map((label, i) => (
                  <ToggleGroupItem key={label} value={String(i)} aria-label={label} className="w-8 flex-none">
                    <Icon svg={deskIcons.aligns[i] ?? ''} size={15} />
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </Row>
          )}
          {props.rotation !== null && (
            <Row label={tr('inspector.rotation')}>
              <label className="relative flex w-16 items-center">
                <input
                  inputMode="decimal"
                  key={props.rotation}
                  defaultValue={String(Math.round(props.rotation * 10) / 10)}
                  className={cn(FIELD, 'h-7 pr-4 text-center font-mono text-xs')}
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
      )}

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
        {props.course !== undefined && (
          <Row label={tr('inspector.line_path')}>
            <Choice name="course" labels={courses} chosen={props.course} onSet={onSet} />
          </Row>
        )}
      </Group>

      {(props.dictionary !== null || props.notes !== null || props.link !== null) && (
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
          {props.link !== null && (
            <Row label={tr('inspector.link')}>
              <Text name="link" value={props.link} placeholder="https://" onSet={onSet} />
            </Row>
          )}
        </Group>
      )}

      <Group title={tr('inspector.colors')}>
        {props.fills && (
          <Row label={tr('inspector.color_fill')}>
            <Colors name="fill" options={props.fills} chosen={props.fill} onSet={onSet} />
          </Row>
        )}
        <Row label={tr('inspector.color_border')}>
          <Colors name="border" options={props.borders} chosen={props.border} onSet={onSet} />
        </Row>
        {props.textColor !== null && (
          <Row label={tr('inspector.color_text')}>
            <Colors name="textColor" options={props.borders} chosen={props.textColor} onSet={onSet} />
          </Row>
        )}
      </Group>
    </div>
  );
}
