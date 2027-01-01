import { useEffect, useLayoutEffect, useReducer, useRef } from 'react';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import type { Shape } from '../core';
import { Images, paint } from '../painter';
import type { Editor } from '../board/editor';

// The comparison of the desktop (panels/compare): the older version and the model as it is now side by side, with
// the list of differences between them; chosen differences are undone in one step.

type Kind = 'added' | 'removed' | 'changed';

interface Pane {
  label: string;
  view: [number, number, number];
  shapes: Shape[];
  marks: { kind: Kind; rect: [number, number, number, number] }[];
}

interface Sheet {
  title: string;
  with: string;
  source: string;
  sources: { label: string; chosen: boolean }[];
  other_file: string;
  revert: string;
  picked: number;
  close: string;
  left: Pane;
  right: Pane;
  heading: string;
  rows: { kind: Kind; mark: string; message: string; picked: boolean; lit: boolean }[];
  migration_toggle: string | null;
  migration: Migration | null;
}

interface Migration {
  title: string;
  hint: string;
  dialects: { label: string; name: string; chosen: boolean }[];
  problems: { severity: 'error' | 'warning' | 'info'; message: string }[];
  text: string;
  empty: string | null;
  copy: string;
  save: string;
}

/** The theme colour each kind of difference is marked with, as the desktop's success, danger and warning. */
const TONES: Record<Kind, string> = { added: '--text', removed: '--danger', changed: '--warning' };
const TONE_CLASSES: Record<Kind, string> = {
  added: 'text-foreground',
  removed: 'text-[var(--danger)]',
  changed: 'text-[var(--warning)]',
};
const SEVERITY_CLASSES = { error: 'text-[var(--danger)]', warning: 'text-[var(--warning)]', info: 'text-[var(--text-faint)]' };
/** The ring around a changed element, as the desktop draws it: 2 units wide and 4 round, scaled with the pane. */
const RING_WIDTH = 2;
const RING_RADIUS = 4;
const QUIET =
  'flex h-7 items-center gap-2 rounded-[8px] border border-input px-[11px] text-[12.5px] font-medium whitespace-pre transition-colors duration-[120ms] hover:bg-accent';

/** The comparison screen over the desk; `onDone` draws the desk again after it closed or changed the model, and
 * `onSave` downloads the migration script. */
export function Compare({
  editor,
  dark,
  images,
  onDone,
  onSave,
}: {
  editor: Editor;
  dark: boolean;
  images: Images | null;
  onDone: () => void;
  onSave: (script: string) => void;
}) {
  const [, render] = useReducer((count: number) => count + 1, 0);
  const left = useRef<HTMLCanvasElement>(null);
  const right = useRef<HTMLCanvasElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const sheet: Sheet | null = JSON.parse(editor.compare_sheet(dark));

  useLayoutEffect(() => {
    const target = left.current;
    if (!target) return;
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      editor.set_compare_pane(entry.contentRect.width, entry.contentRect.height);
      render();
    });
    observer.observe(target);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const keyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      event.stopImmediatePropagation();
      close();
    };
    window.addEventListener('keydown', keyDown, true);
    return () => window.removeEventListener('keydown', keyDown, true);
  }, []);

  useEffect(() => {
    if (!sheet || !images) return;
    const style = getComputedStyle(document.documentElement);
    for (const [target, pane] of [
      [left.current, sheet.left],
      [right.current, sheet.right],
    ] as const) {
      if (!target) continue;
      const ratio = window.devicePixelRatio || 1;
      const box = target.getBoundingClientRect();
      target.width = Math.round(box.width * ratio);
      target.height = Math.round(box.height * ratio);
      const ctx = target.getContext('2d');
      if (!ctx) continue;
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      ctx.clearRect(0, 0, box.width, box.height);
      const [ox, oy, zoom] = pane.view;
      paint(ctx, pane.shapes, { ox, oy, zoom }, images);
      ctx.lineWidth = RING_WIDTH * zoom;
      for (const mark of pane.marks) {
        const [x, y, w, h] = mark.rect;
        ctx.strokeStyle = style.getPropertyValue(TONES[mark.kind]).trim();
        ctx.beginPath();
        ctx.roundRect(ox + x * zoom, oy + y * zoom, w * zoom, h * zoom, RING_RADIUS * zoom);
        ctx.stroke();
      }
    }
  });

  function close() {
    editor.close_compare();
    onDone();
  }

  function hover(side: boolean, event: React.MouseEvent<HTMLCanvasElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    if (editor.compare_hover(side, event.clientX - box.left, event.clientY - box.top)) render();
  }

  async function pickFile(files: FileList | null) {
    const picked = files?.[0];
    if (!picked) return;
    editor.compare_file(picked.name, new Uint8Array(await picked.arrayBuffer()));
    onDone();
    render();
  }

  function copyScript() {
    const script = editor.compare_script(true);
    render();
    if (script) void navigator.clipboard.writeText(script).catch((error: unknown) => console.warn(error));
  }

  function saveScript() {
    const script = editor.compare_script(false);
    if (script) onSave(script);
  }

  const migration = (data: Migration) => (
    <div className="flex flex-col gap-3 p-3">
      <div className="text-[13px] leading-[21px] font-semibold">{data.title}</div>
      <div className="text-[12.5px] text-muted-foreground">{data.hint}</div>
      <div className="flex flex-wrap gap-1">
        {data.dialects.map((dialect) => (
          <button
            key={dialect.name}
            className={cn(
              'rounded-[7px] border px-2 py-1 text-[11.5px] leading-[14px]',
              dialect.chosen ? 'border-foreground text-foreground' : 'border-[var(--hairline-strong)] text-muted-foreground',
            )}
            onClick={() => editor.compare_dialect(dialect.name) && render()}
          >
            {dialect.label}
          </button>
        ))}
      </div>
      {data.problems.length > 0 && (
        <div className="flex flex-col gap-1 rounded-[7px] border border-[var(--hairline)] bg-[var(--raised)] p-2">
          {data.problems.map((problem, i) => (
            <div key={i} className="flex gap-2 text-[12.5px]">
              <span className={cn('flex-none', SEVERITY_CLASSES[problem.severity])}>●</span>
              {problem.message}
            </div>
          ))}
        </div>
      )}
      <div className="rounded-[7px] border border-[var(--hairline)] bg-[var(--sheet)] p-3 font-mono text-[11.5px] leading-[19px] whitespace-pre-wrap">
        {data.empty ? <span className="text-muted-foreground">{data.empty}</span> : data.text.split('\n').map((line, i) => <div key={i} className="min-h-4">{line}</div>)}
      </div>
      <div className={cn('flex gap-2', data.empty && 'opacity-45')}>
        <button className={QUIET} onClick={copyScript}>
          {data.copy}
        </button>
        <button className={QUIET} onClick={saveScript}>
          {data.save}
        </button>
      </div>
    </div>
  );

  if (!sheet) return null;
  const pane = (side: boolean, data: Pane, target: React.RefObject<HTMLCanvasElement | null>) => (
    <div className="flex h-full min-w-0 flex-1 flex-col bg-[var(--sheet)]">
      <div className="flex h-[30px] flex-none items-center border-b border-[var(--hairline)] bg-[var(--panel)] px-3 text-[12.5px] text-muted-foreground">
        <span className="min-w-0 truncate">{data.label}</span>
      </div>
      <canvas
        ref={target}
        className="min-h-0 w-full flex-1"
        onMouseMove={(event) => hover(side, event)}
        onMouseLeave={() => editor.compare_hover_row(-1) && render()}
      />
    </div>
  );

  return (
    <div className="absolute inset-0 z-30 flex flex-col bg-[var(--sheet)] text-foreground">
      <header className="flex h-11 flex-none items-center justify-between border-b border-[var(--hairline)] bg-[var(--panel)] px-3">
        <div className="flex items-center gap-3">
          <span className="text-[15px] leading-5 font-semibold">{sheet.title}</span>
          <span className="text-[12.5px] text-muted-foreground">{sheet.with}</span>
          <DropdownMenu>
            <DropdownMenuTrigger className={QUIET}>
              {`${sheet.source}  ▾`}
            </DropdownMenuTrigger>
            <DropdownMenuContent desk align="start" className="max-h-[60vh] min-w-[320px] overflow-y-auto">
              {sheet.sources.map((source, i) => (
                <DropdownMenuItem desk key={i} onSelect={() => editor.compare_with(i) && (onDone(), render())}>
                  <span className="w-4 flex-none text-center">{source.chosen ? '✓' : ''}</span>
                  {source.label}
                </DropdownMenuItem>
              ))}
              <DropdownMenuItem desk onSelect={() => file.current?.click()}>
                <span className="w-4 flex-none" />
                {sheet.other_file}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <input ref={file} type="file" className="hidden" onChange={(event) => void pickFile(event.currentTarget.files).then(() => (event.target.value = ''))} />
        </div>
        <div className="flex gap-2">
          {sheet.migration_toggle && (
            <button className={QUIET} onClick={() => editor.compare_migration(!sheet.migration) && render()}>
              {sheet.migration_toggle}
            </button>
          )}
          <button
            disabled={sheet.picked === 0}
            className="h-7 rounded-[8px] bg-primary px-3 text-[12.5px] font-medium text-primary-foreground transition-colors duration-[120ms] enabled:hover:bg-[var(--primary-hover)] disabled:bg-primary/15 disabled:text-foreground/40"
            onClick={() => editor.revert_compared() && (onDone(), render())}
          >
            {sheet.revert}
          </button>
          <button className={QUIET} onClick={close}>
            {sheet.close}
          </button>
        </div>
      </header>
      <div className="flex min-h-0 flex-1">
        {pane(true, sheet.left, left)}
        <div className="h-full w-[340px] flex-none overflow-y-auto border-x border-[var(--hairline)] bg-[var(--panel)]" onMouseLeave={() => editor.compare_hover_row(-1) && render()}>
          {sheet.migration ? (
            migration(sheet.migration)
          ) : (
            <>
              <div className="px-3 pt-3 pb-2 text-[12.5px] font-semibold">{sheet.heading}</div>
              {sheet.rows.map((row, i) => (
                <button
                  key={i}
                  className={cn('flex w-full items-center py-1 pr-3 pl-[14px] text-left text-[11.5px] leading-[18px]', row.lit && 'bg-[var(--hover)]')}
                  onMouseEnter={() => editor.compare_hover_row(i) && render()}
                  onClick={() => editor.compare_pick(i) && render()}
                >
                  <span
                    className={cn(
                      'grid size-3.5 flex-none place-items-center rounded-[4px] border text-[10px] leading-none',
                      row.picked ? 'border-[var(--accent)] bg-[var(--accent)] text-[var(--on-accent)]' : 'border-[var(--text-muted)]',
                    )}
                  >
                    {row.picked ? '✓' : ''}
                  </span>
                  <span className={cn('ml-0.5 w-3 flex-none font-mono', TONE_CLASSES[row.kind])}>{row.mark}</span>
                  <span className="ml-1 min-w-0 flex-1">{row.message}</span>
                </button>
              ))}
            </>
          )}
        </div>
        {pane(false, sheet.right, right)}
      </div>
    </div>
  );
}
