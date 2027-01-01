import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { FitIcon as Icon } from './FitIcon';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import type { Bar, Palettes } from '../board/editor';
import { deskIcons } from './icons';
import chevron from '../../../../crates/cardinal/assets/ui-icons/chevron-down.svg?raw';

// The desktop's format bar (crates/cardinal/src/canvas/format_bar.rs): a floating row over the selection with what
// every selected element takes, then the text's style, colour, size, alignment and a reset.

const BAR_H = 34;
/** Room left between the selection and the bar, so the link port above a shape stays clickable. */
const BAR_GAP = 32;
const EDGE = 8;

const BUTTON =
  'grid h-7 min-w-7 place-items-center rounded-md px-1 text-foreground transition-colors duration-[120ms] hover:bg-accent aria-pressed:bg-recessed data-[state=open]:bg-recessed';

function Button({ label, pressed, onClick, children }: { label: string; pressed?: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button aria-label={label} aria-pressed={pressed} className={BUTTON} onClick={onClick}>
          {children}
        </button>
      </TooltipTrigger>
      <TooltipContent side="top">{label}</TooltipContent>
    </Tooltip>
  );
}

/** A button opening a popover under the bar; like the desktop's, the popover lines up with the bar's left edge and
 * leaves the focus where it was. */
function Pop({ label, face, open, onOpen, children }: { label: string; face: ReactNode; open?: boolean; onOpen?: (open: boolean) => void; children: ReactNode }) {
  const trigger = useRef<HTMLButtonElement>(null);
  const [shift, setShift] = useState(0);
  const measure = () => {
    const button = trigger.current;
    const bar = button?.closest('[role="toolbar"]');
    if (button && bar) setShift(bar.getBoundingClientRect().left - button.getBoundingClientRect().left);
  };
  useLayoutEffect(() => {
    if (open) measure();
  }, [open]);
  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        if (next) measure();
        onOpen?.(next);
      }}
    >
      <Tooltip>
        <TooltipTrigger asChild>
          <PopoverTrigger asChild>
            <button ref={trigger} aria-label={label} className={cn(BUTTON, 'flex items-center gap-1')}>
              {face}
              <Icon svg={chevron} size={12} className="text-muted-foreground" />
            </button>
          </PopoverTrigger>
        </TooltipTrigger>
        <TooltipContent side="top">{label}</TooltipContent>
      </Tooltip>
      <PopoverContent
        side="bottom"
        align="start"
        alignOffset={shift}
        sideOffset={8}
        tabIndex={-1}
        className="outline-none"
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus();
        }}
      >
        {children}
      </PopoverContent>
    </Popover>
  );
}

function Divider() {
  return <span className="mx-1 h-[18px] w-px flex-none bg-border" aria-hidden="true" />;
}

/** A colour to pick (crates/cardinal/src/inspector/colors.rs `swatch`): a 16 px rounded square, or an 18 px circle on
 * the format bar; `null` is the theme's own, crossed out. The chosen one is ringed in ink two pixels out. */
export function Swatch({ fill, edge, on, label, round = false, onPick }: { fill: string | null; edge?: string | null; on: boolean; label: string; round?: boolean; onPick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button aria-label={label} aria-pressed={on} className={cn('grid flex-none place-items-center border border-transparent p-[2px] aria-pressed:border-foreground', round ? 'rounded-full' : 'rounded-[7px]')} onClick={onPick}>
          <span
            className={cn('grid place-items-center', round ? 'size-[18px] rounded-full' : 'size-4 rounded-[5px]', edge ? 'border-2' : 'border border-[var(--hairline-strong)]')}
            style={{ background: fill ?? undefined, borderColor: edge ?? undefined }}
          >
            {!fill && !edge && <Icon svg={deskIcons.close} size={10} className="text-muted-foreground" />}
          </span>
        </button>
      </TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  );
}

function Swatches({ colors, chosen, name, onSet }: { colors: string[]; chosen: string | null; name: string; onSet: (name: string, value: string) => void }) {
  const same = (color: string | null) => (color ?? '').toLowerCase() === (chosen ?? '').toLowerCase();
  return (
    <div className="flex gap-0.5">
      <Swatch round fill={null} on={chosen === null} label={tr('inspector.color_default')} onPick={() => onSet(name, 'default')} />
      {colors.map((color) => (
        <Swatch round key={color} fill={color} on={same(color)} label={color} onPick={() => onSet(name, color)} />
      ))}
    </div>
  );
}

/** `quick` counts the quick actions asked for; each opens the first colour the selection takes. */
export function FormatBar({
  bar,
  palettes,
  width,
  height,
  quick,
  onSet,
  onService,
}: {
  bar: Bar;
  palettes: Palettes;
  width: number;
  height: number;
  quick: number;
  onSet: (name: string, value: string) => void;
  onService: (id: number) => void;
}) {
  const row = useRef<HTMLDivElement>(null);
  const [measured, setMeasured] = useState(0);
  const [shown, setShown] = useState<string | null>(null);
  const asked = useRef(quick);
  useEffect(() => {
    if (quick === asked.current) return;
    asked.current = quick;
    setShown(bar.offer.fill ? 'fill' : bar.offer.border ? 'border' : null);
  }, [quick, bar.offer.fill, bar.offer.border]);
  const pop = (name: string) => ({ open: shown === name, onOpen: (open: boolean) => setShown(open ? name : null) });
  useLayoutEffect(() => {
    const now = row.current?.offsetWidth ?? 0;
    if (Math.abs(now - measured) > 0.5) setMeasured(now);
  });
  const { offer, look } = bar;
  if (bar.x + bar.w < 0 || bar.y + bar.h < 0 || bar.x > width || bar.y > height) return null;
  if (!look && !offer.fill && !offer.border && !offer.looks && !offer.line && offer.corners === null && offer.service === null) return null;
  const x = Math.min(Math.max(bar.x + bar.w / 2 - measured / 2, EDGE), Math.max(width - measured - EDGE, EDGE));
  const above = bar.y - BAR_GAP - BAR_H;
  const y = above >= EDGE ? above : Math.min(bar.y + bar.h + BAR_GAP, height - BAR_H - EDGE);
  const flags: [keyof typeof deskIcons, 'bold' | 'italic' | 'underline' | 'strike'][] = [
    ['bold', 'bold'],
    ['italic', 'italic'],
    ['underline', 'underline'],
    ['strike', 'strike'],
  ];
  const styled = offer.fill || offer.border || offer.looks || offer.line || offer.corners !== null || offer.service !== null;

  return (
    <div
      ref={row}
      role="toolbar"
      aria-label={tr('inspector.format')}
      className="absolute z-10 flex items-center gap-1 rounded-md border border-[var(--hairline-strong)] bg-[var(--raised)] px-1 shadow-[var(--float-shadow)]"
      style={{ left: x, top: y, height: BAR_H, visibility: measured ? 'visible' : 'hidden' }}
      onPointerDown={(event) => event.stopPropagation()}
    >
      {offer.fill && (
        <Pop {...pop('fill')} label={tr('inspector.color_fill')} face={<span className="size-4 rounded-full border border-[var(--hairline-strong)]" style={{ background: bar.fill ?? 'var(--raised)' }} />}>
          <Swatches colors={palettes.fills} chosen={bar.fill} name="fill" onSet={onSet} />
        </Pop>
      )}
      {offer.border && (
        <Pop
          {...pop('border')}
          label={offer.line ? tr('inspector.color_line') : tr('inspector.color_border')}
          face={<span className="size-4 rounded-full border-2" style={{ borderColor: bar.border ?? 'var(--foreground)' }} />}
        >
          <Swatches colors={palettes.inks} chosen={bar.border} name="border" onSet={onSet} />
        </Pop>
      )}
      {offer.line && (
        <Pop
          label={tr('canvas.format.line')}
          face={
            <span className="flex w-4 flex-col gap-[2px]" aria-hidden="true">
              {[1, 2, 3].map((w) => (
                <i key={w} className="block bg-foreground" style={{ height: w }} />
              ))}
            </span>
          }
        >
          <div className="grid grid-cols-[52px_auto] items-center gap-2 text-xs text-muted-foreground">
            <span>{tr('canvas.format.width')}</span>
            <div className="flex gap-0.5">
              {palettes.widths.map((w, i) => (
                <Button key={w} label={`${tr('canvas.format.width')} ${w}`} pressed={bar.lineWidth === i} onClick={() => onSet('lineWidth', String(i))}>
                  <i className="block w-5 bg-foreground" style={{ height: Math.max(w, 1) }} />
                </Button>
              ))}
            </div>
            <span>{tr('canvas.format.dash')}</span>
            <div className="flex gap-0.5">
              <Button label={tr('canvas.format.dash_solid')} pressed={!bar.dashed} onClick={() => onSet('dashed', 'false')}>
                <i className="block h-[1.5px] w-5 bg-foreground" />
              </Button>
              <Button label={tr('canvas.format.dash_dashed')} pressed={bar.dashed} onClick={() => onSet('dashed', 'true')}>
                <span className="flex gap-[3px]">
                  {[0, 1, 2].map((i) => (
                    <i key={i} className="block h-[1.5px] w-[5px] bg-foreground" />
                  ))}
                </span>
              </Button>
            </div>
            <span>{tr('canvas.format.arrow')}</span>
            <div className="flex gap-0.5">
              <Button label={tr('canvas.format.arrow_none')} pressed={!bar.arrow} onClick={() => onSet('arrow', 'false')}>
                —
              </Button>
              <Button label={tr('canvas.format.arrow_end')} pressed={bar.arrow} onClick={() => onSet('arrow', 'true')}>
                →
              </Button>
            </div>
          </div>
        </Pop>
      )}
      {offer.looks && (
        <Pop label={tr('menu.looks')} face={<span className="text-[12.5px] text-muted-foreground">{tr('menu.looks')}</span>}>
          <div className="flex gap-0.5">
            <Swatch round fill={null} on={bar.fill === null && bar.border === null} label={tr('inspector.color_default')} onPick={() => onSet('look', 'none')} />
            {palettes.looks.map(([fill, border], i) => (
              <Swatch round
                key={fill + border}
                fill={fill}
                edge={border}
                on={bar.fill?.toLowerCase() === fill.toLowerCase() && bar.border?.toLowerCase() === border.toLowerCase()}
                label={fill}
                onPick={() => onSet('look', String(i))}
              />
            ))}
          </div>
        </Pop>
      )}
      {offer.corners !== null && (
        <Button label={tr('canvas.format.corners')} onClick={() => onSet('corners', String(!offer.corners))}>
          <span className={cn('size-3.5 border-[1.5px] border-foreground', offer.corners ? 'rounded-[5px]' : 'rounded-none')} />
        </Button>
      )}
      {offer.service !== null && (
        <Button label={tr('inspector.service_pick')} onClick={() => offer.service !== null && onService(offer.service)}>
          <Icon svg={deskIcons.server} size={15} />
        </Button>
      )}
      {look && (
        <>
          {styled && <Divider />}
          {flags.map(([icon, name]) => (
            <Button key={name} label={tr(`canvas.format.${name}`)} pressed={look[name]} onClick={() => onSet(name, '')}>
              <Icon svg={deskIcons[icon] as string} size={15} />
            </Button>
          ))}
          <Divider />
          <Pop label={tr('canvas.format.color')} face={<Icon svg={deskIcons.baseline} size={15} style={{ color: look.color ?? undefined }} />}>
            <Swatches colors={palettes.textColors} chosen={look.color} name="formatColor" onSet={onSet} />
          </Pop>
          <Pop label={tr('canvas.format.highlight')} face={<Icon svg={deskIcons.highlighter} size={15} className="text-muted-foreground" />}>
            <div className="flex gap-0.5">
              <Swatch round fill={null} on={false} label={tr('inspector.color_default')} onPick={() => onSet('highlight', 'none')} />
              {palettes.highlights.map((color) => (
                <Swatch round key={color} fill={color} on={false} label={color} onPick={() => onSet('highlight', color)} />
              ))}
            </div>
          </Pop>
          <Divider />
          <Button label={tr('canvas.format.smaller')} onClick={() => onSet('formatSize', 'down')}>
            <Icon svg={deskIcons.smaller} size={15} />
          </Button>
          <span className="flex min-w-[22px] justify-center text-[12.5px] text-muted-foreground">{String(Math.round(look.size * 10) / 10)}</span>
          <Button label={tr('canvas.format.bigger')} onClick={() => onSet('formatSize', 'up')}>
            <Icon svg={deskIcons.bigger} size={15} />
          </Button>
          {look.alignable && (
            <>
              <Divider />
              {(['align_left', 'align_center', 'align_right'] as const).map((key, i) => (
                <Button key={key} label={tr(`canvas.format.${key}`)} pressed={look.align === i} onClick={() => onSet('formatAlign', String(i))}>
                  <Icon svg={deskIcons.aligns[i] ?? ''} size={15} />
                </Button>
              ))}
              <Button label={tr('canvas.format.wrap')} pressed={look.wrap} onClick={() => onSet('wrap', String(!look.wrap))}>
                <Icon svg={deskIcons.wrap} size={15} />
              </Button>
            </>
          )}
          <Divider />
          <Button label={tr('canvas.format.clear')} onClick={() => onSet('clear', '')}>
            <Icon svg={deskIcons.clearFormat} size={15} />
          </Button>
        </>
      )}
    </div>
  );
}
