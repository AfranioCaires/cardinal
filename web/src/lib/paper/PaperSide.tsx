import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import { FIELD, QUIET } from '../desk/Inspector';
import { blockIcons, paperIcons } from './icons';
import type { CommentsPanel, Props, Source, Writer } from './writer';

// The side area of a document (crates/cardinal/src/panels/side.rs with paper/props.rs, props/live.rs and
// paper/comments.rs): the Properties of the document or of the selected block, the Comments, and the rail that picks
// between them and hides the area.

export type PaperPanel = 'properties' | 'comments';

const AUTHOR = 'cardinal/author';
/** The widths a diagram block's Width choices set (props.rs `WIDTHS`), as they read. */
const WIDTH_LABELS = ['50%', '75%', '100%'];
const ALIGN_ICONS = [paperIcons.alignStart, paperIcons.alignCenter, paperIcons.alignEnd];
const ALIGN_LABELS = ['paper.align.start', 'paper.align.center', 'paper.align.end'];

type OnSet = (name: string, value: string) => void;

/** The first heading of the panel (props.rs `title`). */
/** Segmented choices as the desktop's small segmented tab bar draws them: a recessed track, the chosen raised. */
export const SEGMENTS = 'h-[30px] w-auto gap-0 rounded-md border-0 bg-[var(--recessed)] p-[2px]';
export const SEGMENT =
  'h-[26px] flex-none rounded-[5px] border-0 px-2 text-[12.5px] font-medium text-muted-foreground hover:bg-transparent hover:text-foreground data-[state=on]:bg-[var(--raised)] data-[state=on]:text-foreground data-[state=on]:shadow-[0_0_0_1px_var(--hairline-strong)]';

function Title({ children }: { children: ReactNode }) {
  return <h3 className="m-0 px-3 pt-3 pb-1 text-[12.5px] leading-5 font-semibold text-foreground">{children}</h3>;
}

/** The heading of a later group, under a rule (props.rs `section`). */
function Section({ children }: { children: ReactNode }) {
  return <h3 className="m-0 mt-2 flex h-8 items-center border-t border-[var(--hairline)] px-3 text-[12.5px] leading-4 font-semibold text-foreground">{children}</h3>;
}

/** A labelled row: the name in a 104 px column, the value filling the rest (props.rs `row`). */
function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-8 items-center gap-2 px-3">
      <span className="w-[104px] flex-none truncate text-[12.5px] leading-4 text-muted-foreground">{label}</span>
      <div className="flex min-w-0 flex-1 items-center">{children}</div>
    </div>
  );
}

/** A count of the Content group, its number in mono type (props.rs `count`). */
function Count({ label, value }: { label: string; value: number }) {
  return (
    <div className="flex h-6 items-center justify-between px-3 text-[12.5px] leading-4">
      <span>{label}</span>
      <span className="font-mono text-[11px] leading-[14px] text-muted-foreground">{value}</span>
    </div>
  );
}

/** A field that is read, not typed into (props.rs `field`). */
function ReadField({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cn('flex h-7 w-full min-w-0 items-center gap-1 overflow-hidden rounded-md border border-[var(--hairline-strong)] bg-[var(--chrome)] px-2 text-[12.5px] leading-4', className)}>
      {children}
    </div>
  );
}

/** The kind's short name on the recessed fill (insert.rs `chip`). */
function Chip({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={cn('flex h-[18px] flex-none items-center rounded-[4px] bg-[var(--recessed)] px-1 font-mono text-[11px] leading-[14px] text-muted-foreground', className)}>{children}</span>;
}

function SourceField({ source }: { source: Source }) {
  return (
    <ReadField className={source.chip ? undefined : 'text-muted-foreground'}>
      {source.chip && <Chip>{source.chip}</Chip>}
      <span className="min-w-0 truncate">{source.name}</span>
    </ReadField>
  );
}

/** A text the person types, set when it loses the focus or on Enter, kept as typed while it has the focus. */
function Typed({ name, value, placeholder, mono = false, onSet }: { name: string; value: string; placeholder?: string; mono?: boolean; onSet: OnSet }) {
  const [typing, setTyping] = useState<string | null>(null);
  return (
    <input
      aria-label={name}
      className={cn(FIELD, 'h-7 bg-transparent', mono && 'font-mono')}
      value={typing ?? value}
      placeholder={placeholder}
      onFocus={() => setTyping(value)}
      onChange={(event) => setTyping(event.currentTarget.value)}
      onBlur={() => {
        if (typing !== null && typing !== value) onSet(name, typing);
        setTyping(null);
      }}
      onKeyDown={(event) => {
        if (event.key === 'Enter') event.currentTarget.blur();
        if (event.key === 'Escape') {
          setTyping(value);
          requestAnimationFrame(() => (event.target as HTMLInputElement).blur());
        }
      }}
    />
  );
}

function Choice({ label, choices, chosen, onPick }: { label: string; choices: { value: string; label: string }[]; chosen: string; onPick: (value: string) => void }) {
  return (
    <Select value={chosen} onValueChange={onPick}>
      <SelectTrigger aria-label={label} className="w-full bg-transparent">
        <SelectValue placeholder={label} />
      </SelectTrigger>
      <SelectContent>
        {choices.map((choice) => (
          <SelectItem key={choice.value} value={choice.value}>
            <span className="truncate">{choice.label}</span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function Segmented({ label, labels, chosen, onPick }: { label: string; labels: string[]; chosen: number; onPick: (index: number) => void }) {
  return (
    <ToggleGroup type="single" aria-label={label} className={SEGMENTS} value={String(chosen)} onValueChange={(value) => value && onPick(Number(value))}>
      {labels.map((name, i) => (
        <ToggleGroupItem key={name} value={String(i)} className={SEGMENT}>
          {name}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

/** A small action of the panel: outlined for the main one, else quiet (props.rs `action`). */
function Action({ icon, label, outline = false, onClick }: { icon: string; label: string; outline?: boolean; onClick: () => void }) {
  return (
    <button
      className={cn(
        'flex h-7 items-center gap-1 rounded-md px-2 text-[12.5px] font-medium text-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)]',
        outline && 'border border-input bg-[var(--raised)]',
      )}
      onClick={onClick}
    >
      <Icon svg={icon} size={15} />
      {label}
    </button>
  );
}

/** The device pixels per point the desktop draws a cover at before fitting it to its card (layout.rs `COVER_SCALE`). */
const COVER_SCALE = 0.5;

/** A cover drawn as the desktop draws it: the page rasterized at [`COVER_SCALE`], then stretched over the card with
 * plain bilinear sampling, which keeps the small text as dark as it reads there. */
function Cover({ svg }: { svg: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const target = canvas.current;
    if (!target) return;
    let live = true;
    const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
    const image = new Image();
    image.src = url;
    image
      .decode()
      .then(() => {
        if (!live) return;
        const page = document.createElement('canvas');
        page.width = Math.max(1, Math.ceil(image.naturalWidth * COVER_SCALE));
        page.height = Math.max(1, Math.ceil(image.naturalHeight * COVER_SCALE));
        page.getContext('2d')?.drawImage(image, 0, 0, page.width, page.height);
        const ratio = window.devicePixelRatio || 1;
        target.width = Math.max(1, Math.round(target.clientWidth * ratio));
        target.height = Math.max(1, Math.round(target.clientHeight * ratio));
        const context = target.getContext('2d');
        if (!context) return;
        context.imageSmoothingQuality = 'low';
        context.drawImage(page, 0, 0, target.width, target.height);
      })
      // A cover that does not decode leaves its card blank, as a cover still being drawn does.
      .catch(() => undefined)
      .finally(() => URL.revokeObjectURL(url));
    return () => {
      live = false;
    };
  }, [svg]);
  return <canvas ref={canvas} aria-hidden className="block size-full" />;
}

/** The bundled looks as cards showing their cover, the paper's own marked (props.rs `aesthetic_cards`). */
function Aesthetics({ writer, dark, choices, chosen, onPick }: { writer: Writer; dark: boolean; choices: { value: string; label: string }[]; chosen: string; onPick: (slug: string) => void }) {
  const [covers, setCovers] = useState<Record<string, string>>({});
  useEffect(() => {
    // Each cover is a layout of its own; they are drawn one at a time between frames.
    let live = true;
    const slugs = choices.map((choice) => choice.value);
    const next = (index: number) => {
      const slug = slugs[index];
      if (!live || slug === undefined) return;
      const svg = writer.aesthetic_cover(slug);
      if (svg) setCovers((drawn) => ({ ...drawn, [slug]: svg }));
      setTimeout(() => next(index + 1), 0);
    };
    setCovers({});
    setTimeout(() => next(0), 0);
    return () => {
      live = false;
    };
  }, [writer, dark, choices.length]);
  return (
    <div className="flex flex-wrap gap-2 px-3 pb-1">
      {choices.map((choice) => {
        const on = choice.value === chosen;
        return (
          <div key={choice.value} className="flex w-[112px] flex-col gap-1">
            <button
              aria-label={choice.label}
              aria-pressed={on}
              className="group h-[158px] w-full rounded-[6px] p-[2px] outline-none focus-visible:shadow-[0_0_0_2px_var(--accent)]"
              onClick={() => onPick(choice.value)}
            >
              <span
                className={cn(
                  'block size-full overflow-hidden rounded-[6px] border bg-white transition-colors duration-[120ms] dark:bg-[var(--panel)]',
                  on ? 'border-[var(--text)]' : 'border-[var(--hairline-strong)] group-hover:border-[var(--text-faint)]',
                )}
              >
                {covers[choice.value] && <Cover svg={covers[choice.value] ?? ''} />}
              </span>
            </button>
            <span className="flex items-center gap-1 text-[12.5px] leading-5 whitespace-nowrap">
              {choice.label}
              {on && <Icon svg={paperIcons.check} size={12} className="text-muted-foreground" />}
            </span>
          </div>
        );
      })}
    </div>
  );
}

function PropertiesPanel({
  writer,
  dark,
  props,
  onSet,
  onLogo,
  onOpen,
  onCopyDdl,
}: {
  writer: Writer;
  dark: boolean;
  props: Props;
  onSet: OnSet;
  onLogo: () => void;
  onOpen: (model: string) => void;
  onCopyDdl: () => void;
}) {
  if (props.kind === 'document') {
    return (
      <div className="flex flex-col pb-3">
        <Title>{tr('paper.props.document')}</Title>
        <Row label={tr('paper.props.name')}>
          <Typed name="name" value={props.name} onSet={onSet} />
        </Row>
        <Row label={tr('paper.props.template')}>
          <Choice label={tr('paper.props.template')} choices={props.templates} chosen={props.templates.find((t) => t.label === props.template)?.value ?? ''} onPick={(value) => onSet('template', value)} />
        </Row>
        <Row label={tr('paper.props.cover')}>
          <Segmented label={tr('paper.props.cover')} labels={[tr('paper.props.cover_light'), tr('paper.props.cover_dark')]} chosen={props.cover} onPick={(index) => onSet('cover', String(index))} />
        </Row>
        <Row label={tr('paper.props.logo')}>
          {props.logo === null ? (
            <button className={QUIET} onClick={onLogo}>
              {tr('paper.props.logo_pick')}
            </button>
          ) : (
            <ReadField className="pr-1">
              <Icon svg={paperIcons.image} size={15} className="text-muted-foreground" />
              <span className="min-w-0 flex-1 truncate">{props.logo}</span>
              <Tooltip>
                <TooltipTrigger asChild>
                  <button aria-label={tr('paper.props.logo_remove')} className="grid size-5 place-items-center rounded-[4px] text-muted-foreground hover:bg-[var(--hover)]" onClick={() => onSet('logo', '')}>
                    <Icon svg={paperIcons.x} size={14} />
                  </button>
                </TooltipTrigger>
                <TooltipContent>{tr('paper.props.logo_remove')}</TooltipContent>
              </Tooltip>
            </ReadField>
          )}
        </Row>
        <Section>{tr('paper.props.aesthetic')}</Section>
        <Aesthetics writer={writer} dark={dark} choices={props.aesthetics} chosen={props.aesthetic} onPick={(slug) => onSet('aesthetic', slug)} />
        <Section>{tr('paper.props.labels')}</Section>
        <Row label={tr('paper.props.code')}>
          <Typed name="code" value={props.code} mono onSet={onSet} />
        </Row>
        <Row label={tr('paper.props.version')}>
          <Typed name="version" value={props.version} mono onSet={onSet} />
        </Row>
        <Row label={tr('paper.props.date')}>
          <Typed name="date" value={props.date} placeholder={props.today} mono onSet={onSet} />
        </Row>
        <Row label={tr('paper.props.highlight')}>
          <Typed name="highlight" value={props.highlight} mono onSet={onSet} />
        </Row>
        <Row label={tr('paper.props.status')}>
          <Choice label={tr('paper.props.status')} choices={props.statuses.map((label, i) => ({ value: String(i), label }))} chosen={String(props.status)} onPick={(value) => onSet('status', value)} />
        </Row>
        <Section>{tr('paper.props.contents')}</Section>
        <Count label={tr('paper.props.diagrams')} value={props.diagrams} />
        <Count label={tr('paper.props.tables')} value={props.tables} />
        <Count label={tr('paper.props.images')} value={props.images} />
        <Count label={tr('paper.props.pages')} value={props.pages} />
      </div>
    );
  }
  if (props.kind === 'diagram') {
    const area = props.area;
    return (
      <div className="flex flex-col pb-3">
        <Title>{props.heading}</Title>
        <Row label={tr('paper.props.source')}>
          <SourceField source={props.source} />
        </Row>
        <Row label={tr('paper.block.crop')}>
          <Segmented label={tr('paper.block.crop')} labels={[tr('paper.block.crop_whole'), tr('paper.block.crop_area')]} chosen={area ? 1 : 0} onPick={(index) => onSet('crop', String(index))} />
        </Row>
        {area && <AreaRows area={area} onSet={onSet} />}
        <Row label={tr('paper.props.link')}>
          <span className="flex items-center gap-1 text-[12.5px] leading-4">
            <Icon svg={props.found ? paperIcons.link : paperIcons.unlink} size={15} className="text-muted-foreground" />
            {props.found ? tr('paper.props.linked') : tr('paper.props.unlinked')}
          </span>
        </Row>
        <div className="flex flex-wrap gap-2 px-3 py-2">
          {props.found ? (
            <>
              <Action icon={paperIcons.externalLink} label={tr('paper.props.open_diagram')} outline onClick={() => onOpen(props.model)} />
              <Action icon={paperIcons.unlink} label={tr('paper.props.unlink')} onClick={() => onSet('unlink', '')} />
            </>
          ) : (
            <>
              <div className="w-full">
                <Choice label={tr('paper.block.choose_diagram')} choices={props.models} chosen="" onPick={(value) => onSet('model', value)} />
              </div>
              <Action icon={paperIcons.trash} label={tr('paper.block.remove')} onClick={() => onSet('remove', '')} />
            </>
          )}
        </div>
        <Section>{tr('paper.props.size')}</Section>
        <Row label={tr('paper.props.width')}>
          <Segmented label={tr('paper.props.width')} labels={WIDTH_LABELS} chosen={props.width} onPick={(index) => onSet('width', String(index))} />
        </Row>
        <Row label={tr('paper.props.align')}>
          <ToggleGroup type="single" aria-label={tr('paper.props.align')} className={SEGMENTS} value={props.align === null ? '' : String(props.align)} onValueChange={(value) => value && onSet('align', value)}>
            {ALIGN_ICONS.map((svg, i) => (
              <ToggleGroupItem key={i} value={String(i)} aria-label={tr(ALIGN_LABELS[i] ?? '')} className={cn(SEGMENT, 'px-1.5')}>
                <Icon svg={svg} size={15} />
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </Row>
        <Section>{tr('paper.props.caption')}</Section>
        <div className="px-3 pt-1 pb-2">
          <ReadField className="border-transparent bg-[var(--recessed)] text-muted-foreground">
            <span className="truncate">{props.legend}</span>
          </ReadField>
        </div>
      </div>
    );
  }
  return (
    <div className="flex flex-col pb-3">
      <Title>{props.title}</Title>
      {props.source && (
        <Row label={tr('paper.props.source')}>
          <Choice label={props.source.name} choices={props.models} chosen="" onPick={(value) => onSet('model', value)} />
        </Row>
      )}
      {props.dialects && (
        <Row label={tr('paper.block.dialect')}>
          <Choice label={tr('paper.block.dialect')} choices={props.dialects[0].map((label, i) => ({ value: String(i), label }))} chosen={String(props.dialects[1])} onPick={(value) => onSet('dialect', value)} />
        </Row>
      )}
      <Section>{tr('paper.props.link')}</Section>
      <Row label={tr('paper.block.state')}>
        <span className="flex items-center gap-1 text-[12.5px] leading-4">
          <Icon svg={props.found ? paperIcons.link : paperIcons.unlink} size={15} className="text-muted-foreground" />
          {props.found ? tr('paper.props.linked') : tr('paper.block.origin_removed')}
        </span>
      </Row>
      <div className="flex flex-wrap gap-2 px-3 py-2">
        {props.found && props.source && <Action icon={paperIcons.externalLink} label={tr('paper.block.open_model')} outline onClick={() => onOpen(props.model)} />}
        {props.ddl && <Action icon={paperIcons.copy} label={tr('paper.block.copy_ddl')} onClick={onCopyDdl} />}
        <Action icon={paperIcons.trash} label={tr('paper.block.remove')} onClick={() => onSet('remove', '')} />
      </div>
    </div>
  );
}

/** The boxes of a cropped area, set together when one loses the focus (props/live.rs `crop_props`). */
function AreaRows({ area, onSet }: { area: [number, number, number, number]; onSet: OnSet }) {
  const [typed, setTyped] = useState<string[] | null>(null);
  const shown = typed ?? area.map(String);
  const box = (index: number, label: string) => (
    <input
      aria-label={label}
      className={cn(FIELD, 'h-7 min-w-0 flex-1 font-mono')}
      value={shown[index] ?? ''}
      onFocus={() => setTyped(shown)}
      onChange={(event) => {
        const next = [...shown];
        next[index] = event.currentTarget.value;
        setTyped(next);
      }}
      onBlur={() => {
        if (typed) onSet('area', typed.join(','));
        setTyped(null);
      }}
      onKeyDown={(event) => {
        if (event.key === 'Enter') event.currentTarget.blur();
      }}
    />
  );
  return (
    <>
      <Row label={tr('paper.block.area')}>
        <div className="flex w-full gap-2">
          {box(0, 'X')}
          {box(1, 'Y')}
        </div>
      </Row>
      <Row label="">
        <div className="flex w-full gap-2">
          {box(2, tr('paper.block.width_short'))}
          {box(3, tr('paper.block.height_short'))}
        </div>
      </Row>
      <div className="px-3 py-2">
        <Action icon={paperIcons.rotateCcw} label={tr('paper.block.crop_reset')} onClick={() => onSet('crop', '0')} />
      </div>
    </>
  );
}

/** A small ghost button of the Comments panel (comments.rs `small_ghost`). */
function Ghost({ children, onClick }: { children: ReactNode; onClick: () => void }) {
  return (
    <button className="h-7 flex-none rounded-md px-2 text-[12.5px] font-medium text-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)]" onClick={onClick}>
      {children}
    </button>
  );
}

function CommentsView({ writer, changes, onChange }: { writer: Writer; changes: number; onChange: () => void }) {
  const [resolvedShown, setResolvedShown] = useState(false);
  const [author, setAuthor] = useState(() => localStorage.getItem(AUTHOR) ?? '');
  const [text, setText] = useState('');
  const [replying, setReplying] = useState<number | null>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const now = () => Math.floor(Date.now() / 1000);
  const panel: CommentsPanel = useMemo(() => JSON.parse(writer.comments(resolvedShown, now())), [writer, changes, resolvedShown]);
  const run = (op: string, id: number, typed = '') => {
    if (writer.comment(op, id, typed, author, now())) onChange();
  };
  const post = () => {
    if (!text.trim()) return;
    run('post', replying ?? 0, text);
    setText('');
    setReplying(null);
  };
  const replyTarget = replying === null ? null : panel.threads.find((thread) => thread.id === replying)?.anchor?.[0];
  const prompt =
    replying !== null
      ? replyTarget
        ? tr('paper.comments.reply_on', { name: replyTarget })
        : tr('comments.replying')
      : panel.target
        ? tr('comments.comment_on', { name: panel.target })
        : tr('comments.comment_model');
  const said = (comment: { author: string; when: string; text: string; resolved: boolean }) => (
    <div className="flex flex-col">
      <div className="flex min-w-0 items-baseline gap-2 text-[11.5px] leading-4">
        <span className="truncate font-semibold">{comment.author}</span>
        <span className="flex-none text-muted-foreground">{comment.when}</span>
      </div>
      <p className={cn('m-0 mt-1 text-[12.5px] leading-[18px] whitespace-pre-wrap select-text', comment.resolved && 'text-muted-foreground')}>{comment.text}</p>
    </div>
  );
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-10 flex-none items-center gap-2 pr-2.5 pl-3 text-[11.5px] leading-4 font-semibold text-muted-foreground">
        <span className="min-w-0 flex-1 truncate">{tr('paper.comments.title')}</span>
        {panel.resolved > 0 && (
          <Ghost onClick={() => setResolvedShown(!resolvedShown)}>{resolvedShown ? tr('comments.hide_resolved') : tr('paper.comments.resolved', { count: panel.resolved })}</Ghost>
        )}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto [scrollbar-width:none]">
        {panel.threads.map((thread, index) => (
          <article key={thread.id} className={cn('p-3', index > 0 && 'border-t border-[var(--hairline)]', thread.active && 'bg-[var(--chrome)]')}>
            {thread.anchor && (
              <button
                aria-label={thread.anchor[0]}
                className="mb-2 -ml-1 flex h-5 max-w-full items-center gap-1 rounded-[4px] px-1 text-[12.5px] leading-4 hover:bg-[var(--hover)]"
                onClick={() => run('select', thread.id)}
              >
                <Icon svg={blockIcons[thread.anchor[1]] ?? paperIcons.fileText} size={15} className="flex-none text-muted-foreground" />
                <span className="min-w-0 truncate underline decoration-[var(--border-hover)]">{thread.anchor[0]}</span>
              </button>
            )}
            {said(thread)}
            {thread.replies.map((reply) => (
              <div key={reply.id} className="mt-3 ml-3">
                {said(reply)}
              </div>
            ))}
            {thread.active && (
              <div className="mt-2 -ml-2 flex gap-1">
                <Ghost
                  onClick={() => {
                    setReplying(thread.id);
                    box.current?.focus();
                  }}
                >
                  {tr('comments.reply')}
                </Ghost>
                <Ghost onClick={() => run('resolve', thread.id)}>{tr('comments.resolve')}</Ghost>
              </div>
            )}
          </article>
        ))}
      </div>
      <div className="flex flex-none flex-col gap-2 border-t border-[var(--hairline)] p-3">
        <div className="flex items-center justify-between gap-2 text-[12.5px] leading-4 text-muted-foreground">
          <span className="truncate">{prompt}</span>
          {replying !== null && <Ghost onClick={() => setReplying(null)}>{tr('comments.cancel_reply')}</Ghost>}
        </div>
        <textarea
          ref={box}
          rows={3}
          className={cn(FIELD, 'resize-none py-1')}
          placeholder={tr('side.comment_placeholder')}
          value={text}
          onChange={(event) => setText(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.shiftKey) {
              event.preventDefault();
              post();
            }
          }}
        />
        <div className="flex items-center gap-2">
          <input
            className={cn(FIELD, 'h-7 flex-1')}
            placeholder={tr('side.author_placeholder')}
            aria-label={tr('side.author_placeholder')}
            value={author}
            onChange={(event) => {
              setAuthor(event.currentTarget.value);
              localStorage.setItem(AUTHOR, event.currentTarget.value);
            }}
          />
          <button
            className="h-7 flex-none rounded-md bg-[var(--primary)] px-3 text-[12.5px] font-medium text-[var(--on-primary)] transition-colors duration-[120ms] hover:bg-[var(--primary-hover)]"
            onClick={post}
          >
            {replying === null ? tr('comments.post') : tr('comments.reply')}
          </button>
        </div>
      </div>
    </div>
  );
}

/** A button of the rail: the panel's icon, pressed while it shows (side.rs `render_side_inner`). */
export function RailButton({ label, icon, pressed = false, onClick }: { label: string; icon: string; pressed?: boolean; onClick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          aria-label={label}
          aria-pressed={pressed}
          className="grid size-7 flex-none place-items-center rounded-md text-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)] aria-pressed:bg-[var(--selected)]"
          onClick={onClick}
        >
          <Icon svg={icon} size={16} />
        </button>
      </TooltipTrigger>
      <TooltipContent side="left">{label}</TooltipContent>
    </Tooltip>
  );
}

export function PaperSide({
  writer,
  dark,
  shown,
  changes,
  onShow,
  onChange,
  onLogo,
  onOpen,
  onCopyDdl,
}: {
  writer: Writer;
  dark: boolean;
  shown: PaperPanel;
  /** Counts the writer's changes, so the panel reads it again. */
  changes: number;
  onShow: (panel: PaperPanel | null) => void;
  /** Called after the panel changed the paper. */
  onChange: () => void;
  onLogo: () => void;
  /** Opens model `model` of the file in its own tab. */
  onOpen: (model: string) => void;
  onCopyDdl: () => void;
}) {
  const props: Props | null = useMemo(() => JSON.parse(writer.props()), [writer, changes]);
  const set: OnSet = (name, value) => {
    if (writer.set_prop(name, value)) onChange();
  };
  const panels: [PaperPanel, string, string][] = [
    ['properties', paperIcons.sliders, tr('side.properties')],
    ['comments', paperIcons.comments, tr('side.comments')],
  ];
  return (
    <>
      <aside className="flex min-h-0 w-80 flex-none flex-col border-l border-[var(--hairline)] bg-[var(--panel)]" aria-label={tr(shown === 'properties' ? 'side.properties' : 'side.comments')}>
        {shown === 'properties' ? (
          <>
            <div className="flex h-10 flex-none items-center border-b border-[var(--hairline)] px-3 text-[12.5px] leading-4 font-semibold">{tr('side.properties')}</div>
            <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto [scrollbar-width:none]">{props && <PropertiesPanel writer={writer} dark={dark} props={props} onSet={set} onLogo={onLogo} onOpen={onOpen} onCopyDdl={onCopyDdl} />}</div>
          </>
        ) : (
          <CommentsView writer={writer} changes={changes} onChange={onChange} />
        )}
      </aside>
      <div className="flex w-10 flex-none flex-col items-center gap-1 border-l border-[var(--hairline)] bg-[var(--panel)] py-1">
        {panels.map(([name, icon, label]) => (
          <RailButton key={name} label={label} icon={icon} pressed={shown === name} onClick={() => onShow(name)} />
        ))}
        <span className="flex-1" />
        <RailButton label={tr('side.hide_panel')} icon={paperIcons.panelClose} onClick={() => onShow(null)} />
      </div>
    </>
  );
}
