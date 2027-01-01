import { useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import type { Properties as Props, Swatch } from './editor';
import { icons } from './icons';

// The body of the sheet of properties (crates/cardinal/src/phone/props.rs): every change lands at once.

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className="m-0 text-[13px] leading-[18px] font-normal text-muted-foreground">{title}</h3>
      {children}
    </section>
  );
}

function Swatches({ name, options, chosen, onSet }: { name: string; options: Swatch[]; chosen: string | null; onSet: (name: string, value: string) => void }) {
  return (
    <ToggleGroup
      type="single"
      value={chosen ?? ''}
      onValueChange={(value) => value && onSet(name, value)}
      className="h-11 gap-0 rounded-none bg-transparent p-0"
    >
      {options.map((option) => (
        <ToggleGroupItem
          key={option.value}
          value={option.value}
          aria-label={option.name}
          className="group h-11 rounded-none data-[state=on]:bg-transparent data-[state=on]:shadow-none"
        >
          <span
            className={cn(
              'relative size-8 rounded-md shadow-[inset_0_0_0_1px_var(--swatch-edge)] group-data-[state=on]:after:absolute group-data-[state=on]:after:-inset-1 group-data-[state=on]:after:rounded-[10px] group-data-[state=on]:after:border-2 group-data-[state=on]:after:border-brand',
              !option.color &&
                'bg-[linear-gradient(to_top_right,transparent_calc(50%-1.75px),var(--danger)_calc(50%-1.75px),var(--danger)_calc(50%+1.75px),transparent_calc(50%+1.75px))]',
            )}
            style={option.color ? { background: option.color } : undefined}
          />
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

function Track({
  name,
  labels,
  chosen,
  glyphs = [],
  words = true,
  mono = false,
  onSet,
}: {
  name: string;
  labels: string[];
  chosen: number | null | undefined;
  glyphs?: string[];
  words?: boolean;
  mono?: boolean;
  onSet: (name: string, value: string) => void;
}) {
  return (
    <ToggleGroup type="single" value={chosen === null || chosen === undefined ? '' : String(chosen)} onValueChange={(value) => value && onSet(name, value)}>
      {labels.map((label, i) => {
        const glyph = glyphs[i];
        return (
          <ToggleGroupItem key={label} value={String(i)} aria-label={label} className={cn(mono && 'font-mono')}>
            {glyph && <Icon svg={glyph} />}
            {words && <span>{label}</span>}
          </ToggleGroupItem>
        );
      })}
    </ToggleGroup>
  );
}

export function Properties({ props, onSet }: { props: Props; onSet: (name: string, value: string) => void }) {
  /** The text as typed, kept while the field has the focus so the element's own text does not overwrite it. */
  const [typing, setTyping] = useState<string | null>(null);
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
  const field = 'border border-input bg-background select-text';

  return (
    <div className="flex flex-col gap-4 px-4 pt-1 pb-4">
      {props.text !== null && (
        <Section title={tr('phone.text')}>
          <Textarea
            rows={1}
            value={typing ?? props.text}
            className="select-text"
            onFocus={() => setTyping(props.text)}
            onBlur={() => setTyping(null)}
            onChange={(event) => {
              setTyping(event.currentTarget.value);
              onSet('text', event.currentTarget.value);
            }}
          />
        </Section>
      )}
      {props.fills && (
        <Section title={tr('inspector.color_fill')}>
          <Swatches name="fill" options={props.fills} chosen={props.fill} onSet={onSet} />
        </Section>
      )}
      <Section title={tr('phone.line')}>
        <Track name="dash" labels={dashes} chosen={props.dash} glyphs={icons.dashes} onSet={onSet} />
      </Section>
      {props.heads !== undefined && (
        <Section title={tr('phone.arrows')}>
          <Track name="heads" labels={heads} chosen={props.heads} onSet={onSet} />
        </Section>
      )}
      {props.course !== undefined && (
        <Section title={tr('inspector.line_path')}>
          <Track name="course" labels={courses} chosen={props.course} onSet={onSet} />
        </Section>
      )}
      {props.size !== null && (
        <div className="flex items-center justify-between text-base leading-[22px]">
          <span>{tr('phone.text_size')}</span>
          <div className="flex h-11 w-[148px] items-center overflow-hidden rounded-md border border-input [&>*]:h-full [&>*]:flex-1">
            <Button variant="ghost" className="h-full rounded-none px-0" aria-label={tr('canvas.format.smaller')} onClick={() => onSet('size', 'down')}>
              <Icon svg={icons.minus} />
            </Button>
            <span className="grid place-items-center border-x border-input font-mono text-base leading-[22px]">{String(props.size).replace('.', ',')}</span>
            <Button variant="ghost" className="h-full rounded-none px-0" aria-label={tr('canvas.format.bigger')} onClick={() => onSet('size', 'up')}>
              <Icon svg={icons.plus} />
            </Button>
          </div>
        </div>
      )}
      <Section title={tr('phone.line_color')}>
        <Swatches name="border" options={props.borders} chosen={props.border} onSet={onSet} />
      </Section>
      <Section title={tr('canvas.format.width')}>
        <Track name="width" labels={props.widths} chosen={props.width} mono onSet={onSet} />
      </Section>
      {props.align !== null && (
        <Section title={tr('phone.align')}>
          <Track name="align" labels={aligns} chosen={props.align} glyphs={icons.aligns} words={false} onSet={onSet} />
        </Section>
      )}
      {props.measures && (
        <Section title={tr('phone.place_and_size')}>
          <div className="grid grid-cols-2 gap-2">
            {measures.map(([name, letter], i) => (
              <label key={name} className="relative flex items-center">
                <span className="absolute left-3 w-3.5 font-mono text-sm leading-[18px] text-muted-foreground">{letter}</span>
                <Input
                  inputMode="decimal"
                  defaultValue={props.measures?.[i]}
                  key={props.measures?.[i]}
                  className={cn(field, 'pr-3 pl-8 font-mono')}
                  onBlur={(event) => onSet(name, event.currentTarget.value)}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') event.currentTarget.blur();
                  }}
                />
              </label>
            ))}
          </div>
        </Section>
      )}
    </div>
  );
}
