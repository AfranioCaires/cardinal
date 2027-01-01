import { useEffect, useLayoutEffect, useReducer, useRef } from 'react';
import { cn } from '@/lib/utils';
import type { Shape } from '../core';
import { Images, paint } from '../painter';
import type { Editor } from '../board/editor';

// The conceptual-to-logical review of the desktop (panels/review): the conceptual model and the logical one it
// becomes side by side, with the decisions to change and the rules applied between them.

interface Pane {
  label: string;
  view: [number, number, number];
  shapes: Shape[];
}

interface Sheet {
  title: string;
  summary: string;
  cancel: string;
  apply: string;
  left: Pane;
  right: Pane;
  errors: string[];
  sync: [string, string] | null;
  changes: { kind: 'added' | 'removed' | 'changed' | 'conflict'; mark: string; message: string }[];
  decisions_heading: string;
  single: string | null;
  decisions: { title: string; detail: string; lit: boolean; choices: { label: string; enabled: boolean; chosen: boolean; recommended: boolean }[] }[];
  recommended: string;
  steps_heading: string;
  steps: { rule: string; chosen: boolean; lit: boolean }[];
}

const CHANGE_COLORS = {
  added: 'text-foreground',
  removed: 'text-[var(--danger)]',
  changed: 'text-foreground',
  conflict: 'text-[var(--warning)]',
};
const ROW_HOVER = 'transition-colors duration-[120ms] hover:bg-[var(--hover)]';

/** The review screen over the desk; `onDone` closes it, after the core applied it or not. */
export function Review({ editor, dark, images, onDone }: { editor: Editor; dark: boolean; images: Images | null; onDone: () => void }) {
  const [, render] = useReducer((count: number) => count + 1, 0);
  const left = useRef<HTMLCanvasElement>(null);
  const right = useRef<HTMLCanvasElement>(null);
  const sheet: Sheet | null = JSON.parse(editor.review_sheet(dark));

  useLayoutEffect(() => {
    const target = left.current;
    if (!target) return;
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      editor.set_review_pane(entry.contentRect.width, entry.contentRect.height);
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
    }
  });

  function close() {
    editor.close_review();
    onDone();
  }

  function hover(side: boolean, event: React.MouseEvent<HTMLCanvasElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    if (editor.review_hover(side, event.clientX - box.left, event.clientY - box.top)) render();
  }

  function focusRow(step: boolean, index: number) {
    if (editor.review_focus_row(step, index)) render();
  }

  if (!sheet) return null;
  const pane = (side: boolean, data: Pane, target: React.RefObject<HTMLCanvasElement | null>) => (
    <div className="flex h-full min-w-0 flex-1 flex-col bg-[var(--sheet)]">
      <div className="flex h-[30px] flex-none items-center border-b border-[var(--hairline)] bg-[var(--panel)] px-3 text-[12.5px] text-muted-foreground">
        <span className="min-w-0 truncate">{data.label}</span>
      </div>
      <canvas ref={target} className="min-h-0 w-full flex-1" onMouseMove={(event) => hover(side, event)} onMouseLeave={() => focusRow(false, -1)} />
    </div>
  );
  const heading = 'px-3 pt-3 pb-1 text-[12.5px] font-semibold';

  return (
    <div className="absolute inset-0 z-30 flex flex-col bg-[var(--sheet)] text-foreground">
      <header className="flex h-11 flex-none items-center justify-between border-b border-[var(--hairline)] bg-[var(--panel)] px-3">
        <div className="flex items-baseline gap-3">
          <span className="text-[15px] leading-5 font-semibold">{sheet.title}</span>
          <span className="text-[12.5px] text-muted-foreground">{sheet.summary}</span>
        </div>
        <div className="flex gap-2">
          <button
            className="flex h-7 items-center gap-2 rounded-[8px] border border-input bg-[var(--raised)] px-3 text-[12.5px] font-medium transition-colors duration-[120ms] hover:bg-accent"
            onClick={close}
          >
            {sheet.cancel}
            <kbd className="grid h-5 min-w-5 place-items-center rounded-[4px] border border-[var(--hairline)] bg-[var(--recessed)] px-1 font-mono text-[11px] font-normal text-muted-foreground">Esc</kbd>
          </button>
          <button
            className="h-7 rounded-[8px] bg-primary px-3 text-[12.5px] font-medium text-primary-foreground transition-colors duration-[120ms] hover:bg-[var(--primary-hover)]"
            onClick={() => {
              editor.apply_review();
              onDone();
            }}
          >
            {sheet.apply}
          </button>
        </div>
      </header>
      <div className="flex min-h-0 flex-1">
        {pane(true, sheet.left, left)}
        <div className="h-full w-[360px] flex-none overflow-y-auto border-x border-[var(--hairline)] bg-[var(--panel)]" onMouseLeave={() => focusRow(false, -1)}>
          {sheet.errors.length > 0 && (
            <div className="flex flex-col gap-1 border-b border-[var(--hairline)] bg-[var(--danger-wash)] p-3">
              {sheet.errors.map((error) => (
                <span key={error} className="text-[12.5px] text-[var(--danger)]">
                  {error}
                </span>
              ))}
            </div>
          )}
          {sheet.sync && (
            <>
              <div className={heading}>{sheet.sync[0]}</div>
              <div className="px-3 pb-2 text-[11.5px] leading-4 text-muted-foreground">{sheet.sync[1]}</div>
              {sheet.changes.map((change, i) => (
                <div key={i} className={cn('flex gap-2 px-3 py-1 text-[12.5px]', change.kind === 'conflict' && 'bg-[var(--hover)]')}>
                  <span className={cn('w-4 flex-none font-mono', CHANGE_COLORS[change.kind])}>{change.mark}</span>
                  <span className="min-w-0 flex-1">{change.message}</span>
                </div>
              ))}
            </>
          )}
          <div className={heading}>{sheet.decisions_heading}</div>
          {sheet.single && <div className="px-3 pb-3 text-[12.5px] text-muted-foreground">{sheet.single}</div>}
          {sheet.decisions.map((decision, i) => (
            <div
              key={i}
              className={cn('flex flex-col gap-2 border-t border-[var(--hairline)] p-3', decision.lit ? 'bg-[var(--selected)]' : ROW_HOVER)}
              onMouseEnter={() => focusRow(false, i)}
            >
              <div className="flex gap-2">
                <span className="w-4 flex-none font-mono text-[11.5px] leading-4 text-muted-foreground">{i + 1}</span>
                <div className="flex min-w-0 flex-col gap-1">
                  <span className="text-[12.5px] leading-4 font-medium">{decision.title}</span>
                  {decision.detail && <span className="text-[11.5px] leading-4 text-muted-foreground">{decision.detail}</span>}
                </div>
              </div>
              {decision.choices.map((choice, option) => (
                <button
                  key={option}
                  disabled={!choice.enabled}
                  className={cn('ml-6 flex min-h-7 items-start gap-2 rounded-[4px] px-2 py-1 text-left text-[12.5px] leading-4', !choice.enabled && 'text-faint')}
                  onClick={() => editor.review_choose(i, option) && render()}
                >
                  <span className="flex h-4 items-center">
                    <span
                      className={cn(
                        'grid size-4 flex-none place-items-center rounded-full',
                        choice.chosen ? 'bg-foreground' : 'border border-[var(--border-hover)] bg-[var(--panel)]',
                      )}
                    >
                      {choice.chosen && <span className="size-1.5 rounded-full bg-[var(--panel)]" />}
                    </span>
                  </span>
                  <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-1">
                    <span className="min-w-0">{choice.label}</span>
                    {choice.recommended && <span className="flex-none font-mono text-[11px] leading-[14px] text-muted-foreground">{sheet.recommended}</span>}
                  </span>
                </button>
              ))}
            </div>
          ))}
          <div className="border-t border-[var(--hairline)] px-3 pt-4 pb-2 text-[12.5px] font-semibold">{sheet.steps_heading}</div>
          {sheet.steps.map((step, i) => (
            <div
              key={i}
              className={cn('flex gap-2 px-3 py-1 text-[12.5px] leading-4', step.lit ? 'bg-[var(--selected)]' : ROW_HOVER)}
              onMouseEnter={() => focusRow(true, i)}
            >
              <span className="w-4 flex-none font-mono text-[11px] leading-4 text-muted-foreground">{i + 1}</span>
              <span className={cn('min-w-0 flex-1', !step.chosen && 'text-muted-foreground')}>{step.rule}</span>
            </div>
          ))}
        </div>
        {pane(false, sheet.right, right)}
      </div>
    </div>
  );
}
