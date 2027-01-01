import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { FitIcon as Icon } from './FitIcon';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import type { Editor } from '../board/editor';
import { deskIcons } from './icons';

// The desktop's find bar (canvas/find.rs and canvas/replace.rs): it floats at the top of the canvas, 460 px wide,
// with the replace row under it when asked.

interface Bar {
  count: string;
  many: boolean;
  all: boolean;
}

const FIELD = 'min-w-0 flex-1 bg-transparent text-[12.5px] leading-5 text-foreground outline-none placeholder:text-faint';
const QUIET =
  'h-7 flex-none rounded-[8px] border border-input bg-[var(--raised)] px-3 text-[12.5px] font-medium text-foreground transition-colors duration-[120ms] hover:bg-accent disabled:opacity-45 disabled:hover:bg-[var(--raised)]';

function Tool({ tip, icon, pressed = false, onClick }: { tip: string; icon: string; pressed?: boolean; onClick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          aria-label={tip}
          aria-pressed={pressed}
          className="grid size-[26px] flex-none place-items-center rounded-md text-muted-foreground transition-colors duration-[120ms] hover:bg-accent hover:text-foreground aria-pressed:bg-[var(--selected)] aria-pressed:text-foreground"
          onClick={onClick}
        >
          <Icon svg={icon} size={14} />
        </button>
      </TooltipTrigger>
      <TooltipContent side="bottom">{tip}</TooltipContent>
    </Tooltip>
  );
}

/** The find bar; `opened` counts the times Ctrl+F or Ctrl+H asked for it, which focuses its search again. */
export function FindBar({
  editor,
  replacing: replaceAsked,
  opened,
  onChange,
  onClose,
}: {
  editor: Editor;
  replacing: boolean;
  opened: number;
  onChange: () => void;
  onClose: () => void;
}) {
  const [query, setQuery] = useState('');
  const [replacement, setReplacement] = useState('');
  const [replacing, setReplacing] = useState(replaceAsked);
  const [bar, setBar] = useState<Bar>(() => JSON.parse(editor.find('', false)));
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    input.current?.focus();
    input.current?.select();
    if (replaceAsked) setReplacing(true);
  }, [opened]);

  function show(json: string) {
    setBar(JSON.parse(json));
    onChange();
  }

  function search(text: string, all = bar.all) {
    setQuery(text);
    show(editor.find(text, all));
  }

  function keys(event: KeyboardEvent, enter: () => void) {
    const ctrl = event.ctrlKey || event.metaKey;
    if (ctrl && !event.altKey && ['f', 'h'].includes(event.key.toLowerCase())) {
      event.preventDefault();
      if (event.key.toLowerCase() === 'h') setReplacing(true);
      input.current?.focus();
      input.current?.select();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      enter();
    }
  }

  const ready = query.trim() !== '';
  const row = (children: ReactNode, line = false) => (
    <div className={cn('flex h-10 items-center gap-1 pr-1.5 pl-3', line && 'gap-2 border-t border-[var(--hairline)]')}>{children}</div>
  );
  return (
    <div className="pointer-events-none absolute top-3 right-0 left-0 z-20 flex justify-center">
      <div className="pointer-events-auto flex w-[460px] max-w-full flex-col rounded-[8px] border border-[var(--hairline-strong)] bg-[var(--raised)] shadow-[var(--float-shadow)]">
        {row(
          <>
            <Icon svg={deskIcons.search} size={16} className="flex-none text-muted-foreground" />
            <input
              ref={input}
              className={cn(FIELD, 'ml-1')}
              value={query}
              placeholder={tr('canvas.find_placeholder')}
              aria-label={tr('canvas.find_placeholder')}
              onChange={(event) => search(event.target.value)}
              onKeyDown={(event) => keys(event, () => show(editor.find_step(event.shiftKey ? -1 : 1)))}
            />
            {ready && (
              <span role="status" className="px-1 text-[12.5px] whitespace-nowrap text-muted-foreground">
                {bar.count}
              </span>
            )}
            {bar.many && <Tool tip={tr('canvas.find_all_models')} icon={deskIcons.files} pressed={bar.all} onClick={() => search(query, !bar.all)} />}
            <Tool tip={tr('canvas.find_prev')} icon={deskIcons.up} onClick={() => show(editor.find_step(-1))} />
            <Tool tip={tr('canvas.find_next')} icon={deskIcons.down} onClick={() => show(editor.find_step(1))} />
            <Tool tip={tr('canvas.replace_toggle')} icon={deskIcons.replace} pressed={replacing} onClick={() => setReplacing(!replacing)} />
            <Tool tip={tr('canvas.close_tip')} icon={deskIcons.close} onClick={onClose} />
          </>,
        )}
        {replacing &&
          row(
            <>
              <Icon svg={deskIcons.replace} size={16} className="flex-none text-muted-foreground" />
              <input
                className={FIELD}
                value={replacement}
                placeholder={tr('canvas.replace_placeholder')}
                aria-label={tr('canvas.replace_placeholder')}
                onChange={(event) => setReplacement(event.target.value)}
                onKeyDown={(event) => keys(event, () => ready && show(editor.replace_one(replacement)))}
              />
              <button className={QUIET} disabled={!ready} onClick={() => show(editor.replace_one(replacement))}>
                {tr('canvas.replace')}
              </button>
              <button className={QUIET} disabled={!ready} onClick={() => show(editor.replace_all(replacement))}>
                {tr('canvas.replace_all')}
              </button>
            </>,
            true,
          )}
      </div>
    </div>
  );
}
