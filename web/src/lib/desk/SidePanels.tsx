import { useMemo, useState, type ReactNode } from 'react';
import { FitIcon as Icon } from './FitIcon';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { tr } from '../i18n';
import type { CheckPanel, Comments, FdPanel, Editor, LayerRow, Note, SqlPanel, TextPanel } from '../board/editor';
import { FIELD, QUIET, SEGMENT, SEGMENTS, STEP } from './Inspector';
import { deskIcons } from './icons';

// The panels of the right strip past the properties (crates/cardinal/src/panels): layers, comments, the model check,
// SQL and the diagram as text. The core answers what each shows; `changes` counts the edits, so a panel asks again
// only when the diagram may have changed.

const AUTHOR = 'cardinal/author';

type Changed = () => void;

/** A delete that asks first, in a popover beside its button. */
export function Confirm({ label, title, detail, confirm, onConfirm }: { label: string; title: string; detail: string; confirm: string; onConfirm: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button className={STEP} aria-label={label}>
          <Icon svg={deskIcons.trash} size={14} />
        </button>
      </PopoverTrigger>
      <PopoverContent align="end" className="flex w-64 flex-col gap-2 p-3">
        <p className="m-0 text-[13px] font-semibold">{title}</p>
        <p className="m-0 text-xs leading-4 text-muted-foreground">{detail}</p>
        <div className="flex justify-end gap-1">
          <button className={QUIET} onClick={() => setOpen(false)}>
            {tr('shell.cancel')}
          </button>
          <button
            className="h-7 rounded-md bg-[var(--danger)] px-3 text-[12.5px] font-medium text-[var(--on-accent)] transition-colors duration-[120ms] hover:opacity-90"
            onClick={() => {
              setOpen(false);
              onConfirm();
            }}
          >
            {confirm}
          </button>
        </div>
      </PopoverContent>
    </Popover>
  );
}

export function LayersPanel({ editor, changes, selected, onChange }: { editor: Editor; changes: number; selected: number; onChange: Changed }) {
  const layers: LayerRow[] = useMemo(() => JSON.parse(editor.layers()), [editor, changes]);
  const [renaming, setRenaming] = useState<number | null>(null);
  const run = (op: string, id: number, value = '') => {
    if (editor.layer(op, id, value)) onChange();
  };
  const active = layers.find((layer) => layer.active);
  return (
    <div className="flex flex-col p-3 pb-4">
      {layers.map((layer) => (
        <div
          key={layer.id}
          className={cn('group flex h-8 items-center gap-0.5 rounded-[var(--radius-row)] pr-2 transition-colors duration-[120ms] hover:bg-[var(--hover)]', layer.active && 'bg-[var(--accent-wash)] hover:bg-[var(--accent-wash)]')}
          onClick={() => run('activate', layer.id)}
        >
          <button className={cn(STEP, 'size-6')} aria-label={tr('side.layer_visible')} aria-pressed={!layer.hidden} onClick={(event) => (event.stopPropagation(), run('visible', layer.id))}>
            <Icon svg={layer.hidden ? deskIcons.eyeOff : deskIcons.eye} size={14} />
          </button>
          <button className={cn(STEP, 'size-6')} aria-label={tr('side.layer_lock')} aria-pressed={layer.locked} onClick={(event) => (event.stopPropagation(), run('lock', layer.id))}>
            <Icon svg={layer.locked ? deskIcons.lock : deskIcons.lockOpen} size={14} />
          </button>
          {renaming === layer.id ? (
            <input
              autoFocus
              defaultValue={layer.name}
              className={cn(FIELD, 'h-6 flex-1')}
              onClick={(event) => event.stopPropagation()}
              onBlur={(event) => {
                run('rename', layer.id, event.currentTarget.value);
                setRenaming(null);
              }}
              onKeyDown={(event) => {
                if (event.key === 'Enter') event.currentTarget.blur();
                if (event.key === 'Escape') setRenaming(null);
              }}
            />
          ) : (
            <span className={cn('min-w-0 flex-1 truncate pl-1 text-[13px]', layer.hidden && 'text-muted-foreground', layer.active && 'text-[var(--accent-text)]')} onDoubleClick={() => setRenaming(layer.id)}>
              {layer.name}
            </span>
          )}
          <span className="font-mono text-xs text-faint">{layer.count}</span>
        </div>
      ))}
      <div className={cn('flex flex-wrap items-center gap-2', layers.length > 0 && 'pt-3')}>
        <button className={QUIET} onClick={() => run('add', 0)}>
          {tr('side.add_layer')}
        </button>
        {active && layers.length > 1 && (
          <>
            <button className={cn(STEP, 'disabled:opacity-40')} disabled={layers[0]?.id === active.id} aria-label={tr('side.layer_up')} onClick={() => run('up', active.id)}>
              <Icon svg={deskIcons.up} size={14} />
            </button>
            <button className={cn(STEP, 'disabled:opacity-40')} disabled={layers[layers.length - 1]?.id === active.id} aria-label={tr('side.layer_down')} onClick={() => run('down', active.id)}>
              <Icon svg={deskIcons.down} size={14} />
            </button>
            <Confirm
              label={tr('side.delete_layer')}
              title={tr('side.delete_layer_title', { name: active.name })}
              detail={tr('side.delete_layer_detail', { count: active.count })}
              confirm={tr('side.delete_layer_confirm')}
              onConfirm={() => run('delete', active.id)}
            />
          </>
        )}
      </div>
      {active && selected > 0 && (
        <button className={cn(QUIET, 'mt-2 self-start')} onClick={() => run('moveHere', active.id)}>
          {tr(selected === 1 ? 'side.move_here_n.one' : 'side.move_here_n.other', { n: selected })}
        </button>
      )}
    </div>
  );
}

function Said({ note, children }: { note: Note; children?: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <div className="flex items-baseline gap-2 text-xs">
        <span className="font-semibold text-foreground">{note.author || tr('comments.anonymous')}</span>
        <span className="text-faint">{note.when}</span>
      </div>
      <p className="m-0 text-[13px] leading-[18px] whitespace-pre-wrap select-text">{note.text}</p>
      {children}
    </div>
  );
}

export function CommentsPanel({ editor, changes, onChange }: { editor: Editor; changes: number; onChange: Changed }) {
  const [resolvedShown, setResolvedShown] = useState(false);
  const [author, setAuthor] = useState(() => localStorage.getItem(AUTHOR) ?? '');
  const [text, setText] = useState('');
  const [replying, setReplying] = useState<number | null>(null);
  const now = () => Math.floor(Date.now() / 1000);
  const panel: Comments = useMemo(() => JSON.parse(editor.comments(resolvedShown, now())), [editor, changes, resolvedShown]);
  const run = (op: string, id: number, typed = '') => {
    if (editor.comment(op, id, typed, author, now())) onChange();
  };
  const post = () => {
    if (!text.trim()) return;
    run('post', replying ?? 0, text);
    setText('');
    setReplying(null);
  };
  return (
    <div className="flex min-h-full flex-col">
      <div className="flex items-center gap-2 px-3 pt-3 pb-1.5">
        <h3 className="m-0 min-w-0 flex-1 truncate text-xs leading-4 font-semibold text-muted-foreground">{panel.scope}</h3>
        {(panel.resolved > 0 || resolvedShown) && (
          <button className={cn(QUIET, 'h-6 text-xs text-muted-foreground')} onClick={() => setResolvedShown(!resolvedShown)}>
            {resolvedShown ? tr('comments.hide_resolved') : tr('comments.show_resolved', { count: panel.resolved })}
          </button>
        )}
      </div>
      <div className="flex flex-1 flex-col gap-3 px-3 pb-3">
        {panel.empty && <p className="m-0 text-[13px] leading-[18px] text-muted-foreground">{panel.empty}</p>}
        {panel.threads.map((thread) => (
          <article key={thread.id} className={cn('flex flex-col gap-2 border-b border-[var(--hairline)] pb-3', thread.resolved && 'opacity-60')}>
            {thread.on && <span className="text-xs text-faint">{thread.on}</span>}
            <Said note={thread} />
            {thread.replies.map((reply) => (
              <div key={reply.id} className="ml-3">
                <Said note={reply} />
              </div>
            ))}
            <div className="flex items-center gap-0.5">
              <button className={cn(QUIET, 'h-6 text-xs')} onClick={() => setReplying(thread.id)}>
                {tr('comments.reply')}
              </button>
              <button className={cn(QUIET, 'h-6 text-xs')} onClick={() => run('resolve', thread.id)}>
                {thread.resolved ? tr('comments.reopen') : tr('comments.resolve')}
              </button>
              <span className="flex-1" />
              <Confirm
                label={tr('comments.delete')}
                title={tr('comments.delete_title')}
                detail={
                  thread.replies.length === 0
                    ? tr('comments.delete_detail_alone')
                    : tr(thread.replies.length === 1 ? 'comments.delete_detail.one' : 'comments.delete_detail.other', { n: thread.replies.length })
                }
                confirm={tr('comments.delete')}
                onConfirm={() => run('delete', thread.id)}
              />
            </div>
          </article>
        ))}
      </div>
      <div className="sticky bottom-0 flex flex-col gap-1.5 border-t border-[var(--hairline)] bg-[var(--chrome)] p-3">
        <div className="flex items-center justify-between gap-2 text-[12.5px] text-muted-foreground">
          <span className="truncate">{replying === null ? panel.target : tr('comments.replying')}</span>
          {replying !== null && (
            <button className={cn(QUIET, 'h-6 text-xs')} onClick={() => setReplying(null)}>
              {tr('comments.cancel_reply')}
            </button>
          )}
        </div>
        <textarea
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
            {tr('comments.post')}
          </button>
        </div>
      </div>
    </div>
  );
}

const DOT: Record<string, string> = { error: 'bg-[var(--danger)]', warning: 'bg-[var(--warning)]', hint: 'bg-[var(--text-muted)]' };

export function CheckPanelView({ editor, changes, onChange }: { editor: Editor; changes: number; onChange: Changed }) {
  const panel: CheckPanel = useMemo(() => JSON.parse(editor.check()), [editor, changes]);
  const [rules, setRules] = useState(false);
  return (
    <div className="flex flex-col px-3 pb-3">
      <div className="flex items-center justify-between pt-2 pb-1">
        <h3 className="m-0 text-[11.5px] leading-4 font-semibold text-muted-foreground">{tr('check.review_heading')}</h3>
        {panel.rules.length > 0 && (
          <button className={QUIET} onClick={() => setRules(!rules)}>
            {rules ? tr('check.hide_rules') : tr('check.choose_rules')}
          </button>
        )}
      </div>
      <p className="m-0 pb-1 text-[12.5px]">{panel.summary ?? tr('check.no_findings')}</p>
      {panel.groups.map((group) => (
        <section key={group.severity}>
          <h4 className="m-0 flex items-center gap-2 pt-2 pb-1 text-[12.5px] font-semibold">
            <span className={cn('size-[7px] rounded-full', DOT[group.severity])} />
            <span>{group.title}</span>
            <span className="text-muted-foreground">{group.findings.length}</span>
          </h4>
          {group.findings.map((finding) => (
            <div key={finding.index} className="-mx-1.5 mb-2 flex flex-col gap-1">
              <button
                className="rounded-[4px] px-1.5 py-1.5 text-left text-[12.5px] leading-[18px] transition-colors duration-[120ms] hover:bg-[var(--hover)]"
                onClick={() => {
                  editor.check_select(finding.index);
                  onChange();
                }}
              >
                {finding.message}
                {finding.why && <span className="mt-0.5 block text-[11.5px] leading-4 text-muted-foreground">{finding.why}</span>}
              </button>
              {finding.fix && !finding.types && (
                <button className={cn(QUIET, 'mx-1.5 self-start')} onClick={() => editor.check_fix(finding.index, '') && onChange()}>
                  {finding.fix}
                </button>
              )}
              {finding.types && (
                <div className="mx-1.5 flex flex-wrap gap-1">
                  {panel.types.map((type) => (
                    <button key={type} className={cn(QUIET, 'font-mono text-xs')} onClick={() => editor.check_fix(finding.index, type) && onChange()}>
                      {type}
                    </button>
                  ))}
                </div>
              )}
            </div>
          ))}
        </section>
      ))}
      {panel.relational && <Workbench editor={editor} changes={changes} onChange={onChange} />}
      {rules &&
        panel.rules.map((rule) => (
          <label key={rule.id} className="flex h-8 items-center justify-between gap-2 text-[12.5px]">
            <span className="truncate">{rule.title}</span>
            <Switch checked={rule.on} onCheckedChange={() => editor.check_rule(rule.id) && onChange()} />
          </label>
        ))}
    </div>
  );
}

/** The normalization workbench of the Check panel (crates/cardinal/src/panels/check/fds.rs): a schema with its
 * functional dependencies, its normal form, what breaks it and the 3NF proposal. */
function Workbench({ editor, changes, onChange }: { editor: Editor; changes: number; onChange: Changed }) {
  const [text, setText] = useState('');
  const [table, setTable] = useState<number | null>(null);
  const [report, setReport] = useState<FdPanel | null>(null);
  const start: { table: number; text: string } | null = useMemo(() => JSON.parse(editor.fds_start()), [editor, changes]);
  const sub = 'm-0 pt-3 pb-1 font-mono text-[11px] leading-[14px] font-semibold text-muted-foreground';
  return (
    <section className="flex flex-col">
      <h3 className="m-0 pt-3 pb-1 text-[11.5px] leading-4 font-semibold text-muted-foreground">{tr('check.normalization_heading')}</h3>
      <textarea
        aria-label={tr('check.normalization_heading')}
        rows={4}
        value={text}
        className={cn(FIELD, 'resize-none py-1 font-mono')}
        onChange={(event) => setText(event.currentTarget.value)}
      />
      <div className="flex gap-2 pt-1">
        <button
          className="h-7 rounded-md bg-[var(--primary)] px-3 text-[12.5px] font-medium text-[var(--on-primary)] transition-colors duration-[120ms] hover:bg-[var(--primary-hover)]"
          onClick={() => {
            setReport(JSON.parse(editor.fds(text, table ?? undefined)));
            onChange();
          }}
        >
          {tr('check.analyze')}
        </button>
        {start && (
          <button
            className={QUIET}
            onClick={() => {
              setTable(start.table);
              setText(start.text);
              setReport(null);
            }}
          >
            {tr('check.use_selected')}
          </button>
        )}
      </div>
      {report?.error && <p className="m-0 pt-2 text-[12.5px] text-[var(--danger)]">{report.error}</p>}
      {report && !report.error && (
        <>
          <div className="flex items-center gap-2 pt-3">
            <span className="rounded-[4px] bg-[var(--recessed)] px-2 py-0.5 text-[12.5px] font-semibold text-muted-foreground">{report.form}</span>
            <span className="text-[11.5px] leading-5 text-muted-foreground">{report.keys}</span>
          </div>
          {report.problems.length === 0 && <p className="m-0 pt-2 text-[11.5px] leading-5 text-foreground">{tr('check.no_violations')}</p>}
          {report.problems.length > 0 && <h4 className={sub}>{tr('check.problems')}</h4>}
          {report.problems.map(([chain, kind, hint]) => (
            <div key={chain} className="mb-2 rounded-[7px] border border-[var(--hairline)] p-2">
              <div className="font-mono text-[12.5px] leading-[18px] text-foreground">{chain}</div>
              <div className="text-[11.5px] leading-5 text-[var(--warning)]">{kind}</div>
              <div className="text-[11.5px] leading-5 text-muted-foreground">{hint}</div>
            </div>
          ))}
          {report.relations.length > 0 && (
            <>
              <h4 className={sub}>{tr('check.proposal_3nf')}</h4>
              {report.relations.map(([key, rest]) => (
                <div key={key} className="font-mono text-[12.5px] leading-5 text-muted-foreground">
                  (<span className="font-semibold text-foreground underline">{key}</span>
                  {rest && <span className="text-foreground">, {rest}</span>})
                </div>
              ))}
              <p className="m-0 pt-1 text-[11.5px] leading-5 text-faint">{tr('check.underlined_key')}</p>
            </>
          )}
          {report.apply && table !== null && (
            <div className="pt-3">
              <button
                className="h-7 rounded-md bg-[var(--primary)] px-3 text-[12.5px] font-medium text-[var(--on-primary)] transition-colors duration-[120ms] hover:bg-[var(--primary-hover)]"
                onClick={() => {
                  if (editor.fds_apply(table, text)) setReport(null);
                  onChange();
                }}
              >
                {report.apply}
              </button>
            </div>
          )}
        </>
      )}
    </section>
  );
}

/** The SQL panel (crates/cardinal/src/panels/sql): the target, its tools, the problems with their fixes and the
 * script. */
export function SqlPanelView({ editor, changes, onChange, onSay }: { editor: Editor; changes: number; onChange: Changed; onSay: (text: string) => void }) {
  const [migration, setMigration] = useState(true);
  const [open, setOpen] = useState<boolean | null>(null);
  const panel: SqlPanel = useMemo(() => JSON.parse(editor.sql(migration)), [editor, changes, migration]);
  const shown = open ?? panel.errors;
  const save = () => {
    const url = URL.createObjectURL(new Blob([panel.text], { type: 'text/plain' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = `${(JSON.parse(editor.diagram_props()) as { name: string }).name || 'schema'}.${panel.ext}`;
    link.click();
    URL.revokeObjectURL(url);
  };
  const tool = (label: string, svg: string, run: () => void) => (
    <button className={STEP} aria-label={label} title={label} onClick={run}>
      <Icon svg={svg} size={15} />
    </button>
  );
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex flex-none flex-col gap-2 border-b border-[var(--hairline)] px-3 py-2">
        <div className="flex items-center gap-2">
          <Select value={panel.target} onValueChange={(name) => editor.set_sql_target(name) && onChange()}>
            <SelectTrigger aria-label={tr('side.sql')} className="w-auto min-w-0">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {panel.targets.map(([name, label]) => (
                <SelectItem key={name} value={name}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <span className="flex-1" />
          <div className="flex items-center gap-1">
            {tool(tr('sql_panel.copy_script'), deskIcons.copy, () =>
              void navigator.clipboard.writeText(panel.text).then(
                () => onSay(tr('sql_panel.script_copied')),
                (error: unknown) => console.warn(error),
              ),
            )}
            {tool(panel.ext === 'sql' ? tr('sql_panel.save_sql') : tr('sql_panel.save_prisma'), deskIcons.download, save)}
            {panel.ext === 'sql' &&
              tool(tr('sql_panel.mark_version'), deskIcons.bookmarkPlus, () => {
                editor.sql_mark();
                setMigration(true);
                onChange();
              })}
          </div>
        </div>
        {panel.prisma && (
          <div className="flex flex-col gap-2">
            <ToggleGroup type="single" className={cn(SEGMENTS, 'self-start')} value={panel.prisma.version} onValueChange={(value) => value && editor.set_prisma('version', value) && onChange()}>
              {['7', '6'].map((version) => (
                <ToggleGroupItem key={version} value={version} className={SEGMENT}>
                  Prisma {version}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
            <ToggleGroup type="single" className={cn(SEGMENTS, 'self-start')} value={String(panel.prisma.provider)} onValueChange={(value) => value && editor.set_prisma('provider', value) && onChange()}>
              {panel.prisma.providers.map((label, i) => (
                <ToggleGroupItem key={label} value={String(i)} className={SEGMENT}>
                  {label}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </div>
        )}
        {panel.version && (
          <ToggleGroup type="single" className={cn(SEGMENTS, 'self-start')} value={panel.migration ? '1' : '0'} onValueChange={(value) => value && setMigration(value === '1')}>
            <ToggleGroupItem value="0" className={SEGMENT}>
              {tr('sql_panel.full_script')}
            </ToggleGroupItem>
            <ToggleGroupItem value="1" className={SEGMENT}>
              {tr('sql_panel.changed_since', { label: panel.version })}
            </ToggleGroupItem>
          </ToggleGroup>
        )}
      </div>
      {panel.heading && (
        <button className="flex h-7 flex-none items-center gap-2 border-b border-[var(--hairline)] px-3 text-left transition-colors duration-[120ms] hover:bg-[var(--hover)]" aria-expanded={shown} onClick={() => setOpen(!shown)}>
          <span className={cn('size-[7px] flex-none rounded-full', panel.errors ? 'bg-[var(--danger)]' : 'bg-[var(--warning)]')} />
          <span className="flex-1 text-[12.5px] text-foreground">{panel.heading}</span>
          <Icon svg={shown ? deskIcons.up : deskIcons.down} size={14} className="text-muted-foreground" />
        </button>
      )}
      {panel.heading && shown && (
        <div className="max-h-[220px] flex-none overflow-y-auto border-b border-[var(--hairline)] py-1">
          {panel.problems.map((problem, i) => (
            <div key={i} className="flex gap-2 px-3 py-1">
              <span className="pt-1">
                <span className={cn('block size-1.5 rounded-full', problem.severity === 'error' ? 'bg-[var(--danger)]' : problem.severity === 'warning' ? 'bg-[var(--warning)]' : 'bg-[var(--text-faint)]')} />
              </span>
              <div className="flex min-w-0 flex-1 flex-col text-[12.5px] leading-5 text-foreground">
                {problem.message}
                <div className="flex flex-wrap gap-1 pt-1">
                  {problem.fixes.map(([fix, label]) => (
                    <button key={fix} className={cn(QUIET, 'h-5 px-2 text-[11.5px]')} onClick={() => editor.sql_fix(i, migration, fix) && onChange()}>
                      {label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          ))}
          {!panel.fixable && <div className="px-3 py-2 text-[11.5px] leading-4 text-muted-foreground">{tr('sql_panel.logical_only_hint')}</div>}
        </div>
      )}
      <pre className="m-0 min-h-0 flex-1 overflow-auto bg-[var(--raised)] p-3 font-mono text-xs leading-[18px] whitespace-pre select-text">{panel.text}</pre>
    </div>
  );
}

/** A line of the text panel as the desktop's editor draws it, broken at the field's edge. The numbers sit in rows that
 * wrap the same way under the field, so a wrapped line keeps one number. */
const WRAPPED = 'pl-[5px] pr-5 whitespace-pre-wrap [overflow-wrap:anywhere]';

export function TextPanelView({ editor, changes, onChange }: { editor: Editor; changes: number; onChange: Changed }) {
  const [language, setLanguage] = useState('');
  const panel: TextPanel = useMemo(() => JSON.parse(editor.text_form(language)), [editor, changes, language]);
  const [typed, setTyped] = useState<string | null>(null);
  const [errors, setErrors] = useState<string[]>([]);
  const text = typed ?? panel.text;
  const gutter = `calc(${String(text.split('\n').length).length}ch + 10px)`;
  return (
    <div className="flex h-full flex-col gap-2 overflow-x-hidden p-3">
      {panel.languages.length > 1 && (
        <ToggleGroup
          type="single"
          className={cn(SEGMENTS, 'self-start')}
          value={panel.language}
          onValueChange={(value) => {
            if (!value) return;
            setLanguage(value);
            setTyped(null);
            setErrors([]);
          }}
        >
          {panel.languages.map((name) => (
            <ToggleGroupItem key={name} value={name} className={SEGMENT}>
              {name}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      )}
      <div className="flex gap-2">
        {panel.writable && (
          <button
            className="h-7 flex-none rounded-md bg-[var(--primary)] px-3 text-[12.5px] font-medium whitespace-nowrap text-[var(--on-primary)] transition-colors duration-[120ms] hover:bg-[var(--primary-hover)]"
            onClick={() => {
              const found: string[] = JSON.parse(editor.apply_text(panel.language, text));
              setErrors(found);
              if (found.length === 0) {
                setTyped(null);
                onChange();
              }
            }}
          >
            {tr('text_panel.apply')}
          </button>
        )}
        <button
          className={cn(QUIET, 'flex-none whitespace-nowrap')}
          onClick={() => {
            setTyped(null);
            setErrors([]);
          }}
        >
          {tr('text_panel.reload')}
        </button>
      </div>
      {panel.hint && <p className="m-0 text-[12.5px] leading-4 text-muted-foreground">{panel.hint}</p>}
      {errors.map((error, i) => (
        <p key={i} className="m-0 text-xs leading-4 text-[var(--danger)]">
          {error}
        </p>
      ))}
      <div className="min-h-64 flex-1 overflow-y-auto rounded-md border border-input focus-within:border-[var(--accent)]">
        <div className="relative min-h-full py-0.5 font-mono text-xs leading-[18px]">
          <div aria-hidden className="select-none">
            {text.split('\n').map((line, i) => (
              <div key={i} className="flex">
                <span className="flex-none pl-[10px] text-right text-muted-foreground" style={{ width: gutter }}>
                  {i + 1}
                </span>
                <span className={cn('min-w-0 flex-1 text-transparent', WRAPPED)}>{line || ' '}</span>
              </div>
            ))}
          </div>
          <textarea
            spellCheck={false}
            aria-label={tr('side.text')}
            className={cn('absolute inset-y-0.5 right-0 resize-none overflow-hidden bg-transparent outline-none', WRAPPED)}
            style={{ left: gutter }}
            value={text}
            readOnly={!panel.writable}
            onChange={(event) => setTyped(event.currentTarget.value)}
          />
        </div>
      </div>
    </div>
  );
}
