import { useMemo, useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { cn } from '@/lib/utils';
import { exampleText, fold, type Catalog, type ExampleEntry } from '../core';
import type { Shelf } from '../files/shelf';
import { Picture } from '../home/Picture';
import { editedLabel } from '../home/time';
import { fileKind, tr } from '../i18n';
import { shellIcons } from './icons';
import { Sketch } from './Sketch';

export type Section = 'all' | 'examples' | 'recent' | 'mine';

/** How many kinds the start screen shows before "Show the N kinds". */
const FIRST_KINDS = 18;
const FIRST_DOCUMENTS = 6;
const FIRST_EXAMPLES = 4;

const texts = new Map<string, string>();

/** The `.cardinal` text of example `id`, built once. */
function exampleOf(id: string): string {
  let text = texts.get(id);
  if (text === undefined) {
    try {
      text = exampleText(id);
    } catch (error) {
      console.error(error);
      text = '';
    }
    texts.set(id, text);
  }
  return text;
}

function matches(query: string, ...haystacks: string[]): boolean {
  const wanted = fold(query.trim());
  return !wanted || haystacks.some((haystack) => fold(haystack).includes(wanted));
}

function Chip({ label, count, on, onClick }: { label: string; count: number; on: boolean; onClick: () => void }) {
  return (
    <button
      className={cn(
        'flex h-7 flex-none items-center gap-1.5 rounded-md px-3 text-[12px] transition-colors duration-[120ms]',
        on ? 'bg-primary text-primary-foreground' : 'text-foreground shadow-[inset_0_0_0_1px_var(--hairline-strong)] hover:bg-accent',
      )}
      onClick={onClick}
    >
      {label}
      <span className={on ? 'opacity-70' : 'text-faint'}>{count}</span>
    </button>
  );
}

function Heading({ title, count, action, onAction }: { title: string; count: number; action?: string; onAction?: () => void }) {
  return (
    <div className="flex items-baseline gap-3">
      <h2 className="text-[15px] leading-6 font-semibold">{title}</h2>
      <span className="text-[12px] text-faint">{count}</span>
      {action && (
        <button className="ml-auto rounded-md px-2 py-1 text-[13px] font-medium transition-colors duration-[120ms] hover:bg-accent" onClick={onAction}>
          {action}
        </button>
      )}
    </div>
  );
}

function SideItem({ icon, label, count, on, onClick }: { icon: string; label: string; count?: number; on: boolean; onClick: () => void }) {
  return (
    <button
      className={cn(
        'flex h-8 w-full items-center gap-3 rounded-md px-3 text-[12px] transition-colors duration-[120ms]',
        on ? 'bg-recessed text-foreground' : 'text-muted-foreground hover:bg-accent hover:text-foreground',
      )}
      onClick={onClick}
    >
      <Icon svg={icon} size={14} />
      <span className="flex-1 text-left">{label}</span>
      {count !== undefined && <span className="text-[12px]">{count}</span>}
    </button>
  );
}

function ExampleCard({ example, categories, dark, onOpen }: { example: ExampleEntry; categories: Map<string, string>; dark: boolean; onOpen: () => void }) {
  return (
    <button className="group flex min-w-0 flex-col gap-2 text-left" onClick={onOpen}>
      <span className="grid h-[170px] place-items-center overflow-hidden rounded-md bg-card shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-shadow duration-[120ms] group-hover:shadow-[inset_0_0_0_1px_var(--border-hover)]">
        <Picture text={exampleOf(example.id)} dark={dark} width={260} height={160} margin={16} />
      </span>
      <span className="truncate text-[13px] font-semibold">{example.label}</span>
      <span className="flex items-center gap-2 text-[13px] text-muted-foreground">
        <span className="rounded-sm bg-recessed px-1.5 font-mono text-[11px] leading-5 tracking-wide text-faint uppercase">{example.chip}</span>
        {categories.get(example.category)}
      </span>
    </button>
  );
}

/** The wide start screen, as the desktop's: kinds to start from, document templates, examples and the stored files. */
export function WideHome({
  catalog,
  shelf,
  dark,
  onKind,
  onExample,
  onDocument,
  onFile,
  onImport,
  onSettings,
}: {
  catalog: Catalog;
  shelf: Shelf;
  dark: boolean;
  onKind: (kind: string) => void;
  onExample: (id: string) => void;
  onDocument: (slug: string) => void;
  onFile: (id: number) => void;
  onImport: () => void;
  onSettings: () => void;
}) {
  const [section, setSection] = useState<Section>('all');
  const [query, setQuery] = useState('');
  const [kindFilter, setKindFilter] = useState<string | null>(null);
  const [exampleFilter, setExampleFilter] = useState<string | null>(null);
  const [allKinds, setAllKinds] = useState(false);
  const [allDocuments, setAllDocuments] = useState(false);
  const categories = useMemo(() => new Map(catalog.categories.map((category) => [category.id, category.label])), [catalog]);
  const workspace = tr('workspace.space_default_name');

  function choose(next: Section) {
    setSection(next);
    setQuery('');
  }

  const kinds = catalog.kinds.filter((kind) => (!kindFilter || kind.category === kindFilter) && matches(query, kind.label, kind.detail));
  const examples = catalog.examples.filter((example) => matches(query, example.label, example.detail));
  const documents = catalog.documents.filter((document) => matches(query, document.label, document.detail));
  const files = shelf.files.filter((file) => matches(query, file.title));

  const titles: Record<Section, string> = {
    all: tr('start.title'),
    examples: tr('start.examples'),
    recent: tr('start.recent'),
    mine: tr('start.mine'),
  };
  const searches: Record<Section, string> = {
    all: tr('start.search.all'),
    examples: tr('start.search.examples'),
    recent: tr('start.search.recent'),
    mine: tr('start.search.mine'),
  };

  let body: ReactNode;
  if (section === 'all') {
    const shownKinds = allKinds || query || kindFilter ? kinds : kinds.slice(0, FIRST_KINDS);
    const shownDocuments = allDocuments || query ? documents : documents.slice(0, FIRST_DOCUMENTS);
    body = (
      <>
        <section className="flex flex-col gap-4">
          <Heading title={tr('start.all_kinds')} count={catalog.kinds.length} />
          <div className="flex flex-wrap gap-2">
            <Chip label={tr('start.filter_all')} count={catalog.kinds.length} on={!kindFilter} onClick={() => setKindFilter(null)} />
            {catalog.categories
              .filter((category) => category.kinds > 0)
              .map((category) => (
                <Chip key={category.id} label={category.label} count={category.kinds} on={kindFilter === category.id} onClick={() => setKindFilter(category.id)} />
              ))}
          </div>
          <div className="grid grid-cols-6 gap-x-4">
            {shownKinds.map((kind) => (
              <button
                key={kind.id}
                title={kind.detail}
                className="flex h-[46px] min-w-0 items-center gap-2 rounded-md pr-2 text-left text-[13px] font-medium transition-colors duration-[120ms] hover:bg-accent"
                onClick={() => onKind(kind.id)}
              >
                <span className="grid h-8 w-11 flex-none place-items-center rounded-md bg-card text-foreground shadow-[inset_0_0_0_1px_var(--hairline-strong)]">
                  <Sketch sketch={kind.sketch} width={34} height={22} />
                </span>
                <span className="truncate">{kind.label}</span>
              </button>
            ))}
          </div>
          {!allKinds && !query && !kindFilter && kinds.length > FIRST_KINDS && (
            <button className="self-start rounded-md px-1 py-1 text-[13px] font-medium hover:bg-accent" onClick={() => setAllKinds(true)}>
              {tr('start.show_all_kinds', { n: kinds.length })}
            </button>
          )}
        </section>
        {documents.length > 0 && (
          <section className="flex flex-col gap-4">
            <Heading
              title={tr('start.documents')}
              count={catalog.documents.length}
              action={!allDocuments && documents.length > FIRST_DOCUMENTS ? tr('start.see_all') : undefined}
              onAction={() => setAllDocuments(true)}
            />
            <div className="grid grid-cols-6 gap-x-9 gap-y-6">
              {shownDocuments.map((document) => (
                <button key={document.id} className="group flex min-w-0 flex-col gap-2 text-left" onClick={() => onDocument(document.id)}>
                  <span className="relative flex aspect-[156/220] flex-col justify-center gap-2 overflow-hidden rounded-sm bg-white px-4 text-[#0a0a0a] shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-shadow duration-[120ms] group-hover:shadow-[inset_0_0_0_1px_var(--border-hover)] dark:bg-[var(--sheet)] dark:text-foreground">
                    {document.blank ? (
                      <Icon svg={shellIcons.plus} size={20} className="mx-auto text-muted-foreground" />
                    ) : (
                      <>
                        <span className="h-px bg-[var(--hairline)]" />
                        <span className="line-clamp-3 text-[11px] leading-4 font-semibold">{document.label}</span>
                        <span className="h-px bg-[var(--hairline)]" />
                      </>
                    )}
                  </span>
                  <span className="line-clamp-2 text-[13px] font-medium">{document.label}</span>
                  <span className="truncate text-[12px] text-muted-foreground">{document.detail}</span>
                </button>
              ))}
            </div>
          </section>
        )}
        {examples.length > 0 && (
          <section className="flex flex-col gap-4">
            <Heading title={tr('start.examples')} count={catalog.examples.length} action={tr('start.see_all')} onAction={() => choose('examples')} />
            <div className="grid grid-cols-4 gap-5">
              {(query ? examples : examples.slice(0, FIRST_EXAMPLES)).map((example) => (
                <ExampleCard key={example.id} example={example} categories={categories} dark={dark} onOpen={() => onExample(example.id)} />
              ))}
            </div>
          </section>
        )}
        {query && kinds.length + documents.length + examples.length === 0 && (
          <p className="text-[13px] text-muted-foreground">{tr('start.no_results', { query })}</p>
        )}
      </>
    );
  } else if (section === 'examples') {
    const groups = catalog.categories
      .filter((category) => (!exampleFilter || category.id === exampleFilter) && category.examples > 0)
      .map((category) => ({ category, examples: examples.filter((example) => example.category === category.id) }))
      .filter((group) => group.examples.length > 0);
    body = (
      <>
        <div className="-mt-4 flex flex-wrap gap-2">
          <Chip label={tr('start.filter_all')} count={catalog.examples.length} on={!exampleFilter} onClick={() => setExampleFilter(null)} />
          {catalog.categories
            .filter((category) => category.examples > 0)
            .map((category) => (
              <Chip key={category.id} label={category.label} count={category.examples} on={exampleFilter === category.id} onClick={() => setExampleFilter(category.id)} />
            ))}
        </div>
        {groups.map(({ category, examples: shown }) => {
          const whole = exampleFilter === category.id || Boolean(query);
          return (
            <section key={category.id} className="flex flex-col gap-4">
              <Heading
                title={category.label}
                count={shown.length}
                action={!whole && shown.length > FIRST_EXAMPLES ? tr('start.see_n', { n: shown.length }) : undefined}
                onAction={() => setExampleFilter(category.id)}
              />
              <div className="grid grid-cols-4 gap-5">
                {(whole ? shown : shown.slice(0, FIRST_EXAMPLES)).map((example) => (
                  <ExampleCard key={example.id} example={example} categories={categories} dark={dark} onOpen={() => onExample(example.id)} />
                ))}
              </div>
            </section>
          );
        })}
        {groups.length === 0 && <p className="text-[13px] text-muted-foreground">{tr('start.no_results', { query })}</p>}
      </>
    );
  } else if (section === 'recent') {
    body =
      files.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">{query ? tr('start.no_results', { query }) : tr('start.no_recent')}</p>
      ) : (
        <div className="grid grid-cols-4 gap-5">
          {files.map((file) => (
            <button key={file.id} className="group flex min-w-0 flex-col gap-2 text-left" onClick={() => onFile(file.id)}>
              <span className="grid h-[170px] place-items-center overflow-hidden rounded-md bg-card shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-shadow duration-[120ms] group-hover:shadow-[inset_0_0_0_1px_var(--border-hover)]">
                {file.kind === 'paper' || file.kind === 'presentation' ? (
                  <span className="px-6 text-center text-[13px] font-semibold">{file.title}</span>
                ) : (
                  <Picture text={file.text} dark={dark} width={260} height={160} margin={16} />
                )}
              </span>
              <span className="truncate text-[13px] font-semibold">{file.title}</span>
              <span className="flex items-center gap-2 text-[13px] text-muted-foreground">
                {fileKind(file.kind)}
                {editedLabel(file.edited) && <span className="text-faint">· {editedLabel(file.edited)}</span>}
              </span>
            </button>
          ))}
        </div>
      );
  } else {
    body = <p className="text-[13px] text-muted-foreground">{tr('start.mine_none')}</p>;
  }

  return (
    <div className="grid h-full min-h-0 grid-cols-[220px_minmax(0,1fr)] bg-background text-foreground">
      <nav className="flex min-h-0 flex-col gap-1 border-r border-border p-2 pt-3">
        <SideItem icon={shellIcons.layoutGrid} label={tr('start.all_templates')} on={section === 'all'} onClick={() => choose('all')} />
        <SideItem icon={shellIcons.image} label={tr('start.examples')} count={catalog.examples.length} on={section === 'examples'} onClick={() => choose('examples')} />
        <SideItem icon={shellIcons.clock} label={tr('start.recent')} count={shelf.files.length} on={section === 'recent'} onClick={() => choose('recent')} />
        <SideItem icon={shellIcons.star} label={tr('start.mine')} count={0} on={section === 'mine'} onClick={() => choose('mine')} />
        <div className="mt-auto">
          <SideItem icon={shellIcons.settings} label={tr('start.settings')} on={false} onClick={onSettings} />
        </div>
      </nav>
      <main className="min-h-0 overflow-y-auto [scrollbar-width:thin]">
        <div className="mx-auto flex max-w-[1240px] flex-col gap-8 px-8 pt-6 pb-12">
          <header className="flex flex-col gap-3">
            <span className="text-[13px] font-semibold">{workspace}</span>
            <div className="flex items-center gap-4">
              <h1 className="flex-1 text-[28px] leading-9 font-semibold tracking-[-0.01em]">{titles[section]}</h1>
              <label className="flex h-7 w-[380px] items-center gap-2 rounded-md px-2 text-muted-foreground shadow-[inset_0_0_0_1px_var(--hairline-strong)] focus-within:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]">
                <Icon svg={shellIcons.search} size={14} />
                <input
                  value={query}
                  onChange={(event) => setQuery(event.currentTarget.value)}
                  placeholder={searches[section]}
                  className="h-full min-w-0 flex-1 bg-transparent text-[13px] text-foreground outline-none placeholder:text-muted-foreground"
                />
              </label>
              <button
                className="flex h-7 flex-none items-center gap-1.5 rounded-md px-3 text-[13px] font-medium shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-accent"
                onClick={onImport}
              >
                <Icon svg={shellIcons.upload} size={14} />
                {tr('start.import')}
              </button>
            </div>
          </header>
          {shelf.failure && (
            <Alert>
              <div className="flex flex-col gap-1">
                <AlertTitle className="text-[13px]">{shelf.failure.title}</AlertTitle>
                <AlertDescription>{shelf.failure.detail}</AlertDescription>
              </div>
              <button className="ml-auto self-start text-muted-foreground" aria-label={tr('shell.dismiss')} onClick={() => (shelf.failure = null)}>
                <Icon svg={shellIcons.close} size={14} />
              </button>
            </Alert>
          )}
          {body}
        </div>
      </main>
    </div>
  );
}
