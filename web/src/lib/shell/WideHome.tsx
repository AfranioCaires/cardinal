import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { ScrollArea } from '@/components/ui/scroll-area';
import { cn } from '@/lib/utils';
import { documentCover, exampleText, themeKey, fold, templateCards, templateFile, templateRemoved, type Catalog, type DocumentEntry, type ExampleEntry } from '../core';
import { saveEntry, storedEntry } from '../files/store';
import type { Shelf } from '../files/shelf';
import { Picture } from '../home/Picture';
import { editedLabel } from '../home/time';
import { fileKind, kindLabel, tr } from '../i18n';
import { shellIcons } from './icons';
import { Sketch } from './Sketch';
import { TEMPLATES } from './Space';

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

/**
 * The desktop's sizes (crates/cardinal/src/shell/start/*). A kit button lays its children out with `gap_1` and
 * `text_sm` of the 13 px rem (3.25 px and 11.375 px) unless a child sets its own; the 2 px transparent ring every
 * plain button carries is kept as padding so the content lands where the desktop's does.
 */
const BUTTON_TEXT = 'text-[11.375px] leading-[18px]';
/** The control type (TextRole::Control): 12.5 px medium on 16. */
const CONTROL_TEXT = 'text-[12.5px] leading-4 font-medium';
const FADE = 'transition-colors duration-[120ms]';

function Chip({ label, count, on, onClick }: { label: string; count: number; on: boolean; onClick: () => void }) {
  return (
    <button
      className={cn(
        'flex h-7 flex-none items-center gap-1 rounded-[8px] border px-3 font-medium',
        BUTTON_TEXT,
        FADE,
        on ? 'border-foreground bg-foreground text-[var(--on-primary)]' : 'border-[var(--hairline-strong)] text-foreground hover:bg-[var(--hover)]',
      )}
      onClick={onClick}
    >
      {label}
      <span className="opacity-70">{count}</span>
    </button>
  );
}

/** A ghost text button at the end of a heading or under a list (parts::link). */
function Link({ label, onClick, className }: { label: string; onClick?: () => void; className?: string }) {
  return (
    <button className={cn('flex h-7 flex-none items-center rounded-[8px] px-[10px] pt-px', CONTROL_TEXT, FADE, 'hover:bg-[var(--hover)]', className)} onClick={onClick}>
      {label}
    </button>
  );
}

function Heading({ title, count, action, onAction }: { title: string; count?: number; action?: string; onAction?: () => void }) {
  return (
    <div className="mb-3 flex h-7 items-center gap-3">
      <h2 className="text-[15px] leading-5 font-semibold">{title}</h2>
      {count !== undefined && <span className="text-[12.5px] leading-4 text-muted-foreground">{count}</span>}
      <span className="flex-1" />
      {action && <Link label={action} onClick={onAction} />}
    </div>
  );
}

function SideItem({ icon, label, count, on, onClick }: { icon: string; label: string; count?: number; on: boolean; onClick: () => void }) {
  return (
    <button
      className={cn(
        'flex h-8 w-full flex-none items-center justify-between rounded-[7px] px-[10px]',
        BUTTON_TEXT,
        FADE,
        on ? 'bg-selected text-foreground' : 'text-muted-foreground hover:bg-[var(--hover)]',
      )}
      onClick={onClick}
    >
      <span className="flex min-w-0 items-center gap-2">
        <Icon svg={icon} size={16} />
        {label}
      </span>
      {count !== undefined && <span className="text-[12.5px] leading-4 font-normal text-muted-foreground">{count}</span>}
    </button>
  );
}

/** The picture box of a card (parts::thumb): on the panel, a hairline that darkens under the pointer. */
const THUMB = 'overflow-hidden rounded-[8px] border border-[var(--hairline-strong)] bg-panel transition-[border-color] duration-[120ms] group-hover:border-faint';

function ExampleCard({ example, categories, dark, onOpen }: { example: ExampleEntry; categories: Map<string, string>; dark: boolean; onOpen: () => void }) {
  return (
    <button className="group flex min-w-0 flex-col items-start gap-2 border-2 border-transparent text-left" onClick={onOpen}>
      <span className={cn('grid aspect-[1.6] w-full place-items-center p-4', THUMB)}>
        <Picture text={exampleOf(example.id)} dark={dark} width={239} height={136} margin={0} />
      </span>
      <span className="w-full truncate text-[13px] leading-5 font-medium">{example.label}</span>
      <span className="flex w-full items-center gap-2">
        <span className="flex h-5 flex-none items-center rounded-[4px] bg-recessed px-2 font-mono text-[11px] leading-[14px] text-muted-foreground">{example.chip}</span>
        <span className="min-w-0 truncate text-[12.5px] leading-4 text-muted-foreground">{categories.get(example.category)}</span>
      </span>
    </button>
  );
}

const covers = new Map<string, string>();
let drawing: Promise<void> = Promise.resolve();

/** Page 1 of template `slug` as the desktop's card shows it, drawn by the core one template at a time in the theme
 * family and accent chosen. */
function useCover(slug: string, dark: boolean, blank: boolean): string | null {
  const key = `${slug}:${dark}:${themeKey()}`;
  const [url, setUrl] = useState(() => covers.get(key) ?? null);
  useEffect(() => {
    if (blank) return;
    const kept = covers.get(key);
    if (kept) {
      setUrl(kept);
      return;
    }
    let live = true;
    drawing = drawing.then(
      () =>
        new Promise<void>((resolve) =>
          setTimeout(() => {
            if (live && !covers.has(key)) {
              try {
                covers.set(key, `data:image/svg+xml;charset=utf-8,${encodeURIComponent(documentCover(slug, dark))}`);
              } catch (error) {
                console.error(error);
              }
            }
            const drawn = covers.get(key);
            if (live && drawn) setUrl(drawn);
            resolve();
          }),
        ),
    );
    return () => {
      live = false;
    };
  }, [key, slug, dark, blank]);
  return blank ? null : url;
}

function DocumentCard({ document, dark, onOpen }: { document: DocumentEntry; dark: boolean; onOpen: () => void }) {
  const cover = useCover(document.id, dark, document.blank);
  return (
    <button className="group flex w-40 flex-none flex-col items-start gap-2 border-2 border-transparent text-left" onClick={onOpen}>
      <span className="grid aspect-[210/297] w-full place-items-center overflow-hidden rounded-[4px] border border-[var(--hairline-strong)] bg-white transition-[border-color] duration-[120ms] group-hover:border-faint dark:bg-panel">
        {cover ? <img src={cover} alt="" className="size-full object-cover" /> : document.blank && <Icon svg={shellIcons.plus} size={20} className="text-faint" />}
      </span>
      <span className="mt-1 line-clamp-2 h-9 w-full text-[13px] leading-[18px] font-medium">{document.label}</span>
      <span className="w-full truncate text-[12.5px] leading-4 text-muted-foreground">{document.detail}</span>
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
  space,
  onTemplate,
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
  /** The workspace's name, shown over the title. */
  space: string;
  /** Opens a new file from the user's template `index` of `list`, called `name`. */
  onTemplate: (list: string, index: number, name: string) => void;
}) {
  const [section, setSection] = useState<Section>('all');
  const [query, setQuery] = useState('');
  const [kindFilter, setKindFilter] = useState<string | null>(null);
  const [exampleFilter, setExampleFilter] = useState<string | null>(null);
  const [allKinds, setAllKinds] = useState(false);
  const [allDocuments, setAllDocuments] = useState(false);
  const categories = useMemo(() => new Map(catalog.categories.map((category) => [category.id, category.label])), [catalog]);
  const [templates, setTemplates] = useState(() => storedEntry(TEMPLATES) ?? '');
  const [removing, setRemoving] = useState<{ index: number; name: string } | null>(null);
  const mine = useMemo(() => templateCards(templates).map((card, index) => ({ ...card, index })), [templates]);
  const shownMine = mine.filter((card) => matches(query, card.name, kindLabel(card.kind)));

  // Templates saved from a tab show up when the start screen comes back.
  useEffect(() => setTemplates(storedEntry(TEMPLATES) ?? ''), [section]);

  function remove(index: number) {
    try {
      const next = templateRemoved(templates, index);
      saveEntry(TEMPLATES, next);
      setTemplates(next);
    } catch (error) {
      shelf.failure = { title: tr('start.template_save_failed', { error: String(error) }), detail: '' };
    }
    setRemoving(null);
  }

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
        <section className="mb-6">
          <Heading title={tr('start.all_kinds')} count={catalog.kinds.length} />
          <div className="mb-3 flex flex-wrap gap-2">
            <Chip label={tr('start.filter_all')} count={catalog.kinds.length} on={!kindFilter} onClick={() => setKindFilter(null)} />
            {catalog.categories
              .filter((category) => category.kinds > 0)
              .map((category) => (
                <Chip key={category.id} label={category.label} count={category.kinds} on={kindFilter === category.id} onClick={() => setKindFilter(category.id)} />
              ))}
          </div>
          <div className="-mx-2 grid grid-cols-[repeat(auto-fill,minmax(165px,1fr))] gap-x-3 gap-y-1">
            {shownKinds.map((kind) => (
              <button
                key={kind.id}
                title={kind.detail}
                className={cn('flex h-[42px] min-w-0 items-center gap-[3.25px] rounded-[7px] px-[10px] text-left', FADE, 'hover:bg-[var(--hover)]')}
                onClick={() => onKind(kind.id)}
              >
                <span className="flex-none rounded-[7px] border border-[var(--hairline)] bg-panel p-1 text-muted-foreground">
                  <Sketch sketch={kind.sketch} width={36} height={22} />
                </span>
                <span className="min-w-0 truncate text-[13px] leading-5 font-medium">{kind.label}</span>
              </button>
            ))}
          </div>
          {!allKinds && !query && !kindFilter && kinds.length > FIRST_KINDS && (
            <Link className="mt-2 -ml-2" label={tr('start.show_all_kinds', { n: kinds.length })} onClick={() => setAllKinds(true)} />
          )}
        </section>
        {documents.length > 0 && (
          <section className="mb-6">
            <Heading
              title={tr('start.documents')}
              count={catalog.documents.length}
              action={!allDocuments && documents.length > FIRST_DOCUMENTS ? tr('start.see_all') : undefined}
              onAction={() => setAllDocuments(true)}
            />
            <div className="flex flex-wrap gap-8">
              {shownDocuments.map((document) => (
                <DocumentCard key={document.id} document={document} dark={dark} onOpen={() => onDocument(document.id)} />
              ))}
            </div>
          </section>
        )}
        {examples.length > 0 && (
          <section className="mb-6">
            <Heading title={tr('start.examples')} count={catalog.examples.length} action={tr('start.see_all')} onAction={() => choose('examples')} />
            <div className="grid grid-cols-4 gap-4">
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
        <div className="mb-4 flex flex-wrap gap-2">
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
            <section key={category.id} className="mb-6">
              <Heading
                title={category.label}
                count={shown.length}
                action={!whole && shown.length > FIRST_EXAMPLES ? tr('start.see_n', { n: shown.length }) : undefined}
                onAction={() => setExampleFilter(category.id)}
              />
              <div className="grid grid-cols-4 gap-4">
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
        <div className="grid grid-cols-4 gap-4">
          {files.map((file) => (
            <button key={file.id} className="group flex min-w-0 flex-col items-start gap-2 border-2 border-transparent text-left" onClick={() => onFile(file.id)}>
              <span className={cn('grid aspect-[1.6] w-full place-items-center p-4', THUMB)}>
                {file.kind === 'paper' || file.kind === 'presentation' ? (
                  <span className="px-6 text-center text-[13px] font-semibold">{file.title}</span>
                ) : (
                  <Picture text={file.text} dark={dark} width={239} height={136} margin={0} />
                )}
              </span>
              <span className="w-full truncate text-[13px] leading-5 font-medium">{file.title}</span>
              <span className="flex w-full items-center gap-2 text-[12.5px] leading-4 text-muted-foreground">
                {fileKind(file.kind)}
                {editedLabel(file.edited) && <span className="text-faint">· {editedLabel(file.edited)}</span>}
              </span>
            </button>
          ))}
        </div>
      );
  } else {
    body =
      shownMine.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">{query ? tr('start.no_results', { query }) : tr('start.mine_none')}</p>
      ) : (
        <div className="grid grid-cols-4 gap-4">
          {shownMine.map((card) => (
            <button
              key={card.index}
              title={tr('start.mine_tip')}
              className="group flex min-w-0 flex-col items-start gap-2 border-2 border-transparent text-left"
              onClick={() => onTemplate(templates, card.index, card.name)}
              onContextMenu={(event) => {
                event.preventDefault();
                setRemoving({ index: card.index, name: card.name });
              }}
            >
              <span className={cn('grid aspect-[1.6] w-full place-items-center p-4', THUMB)}>
                <Picture text={templateFile(templates, card.index)} dark={dark} width={239} height={136} margin={0} />
              </span>
              <span className="w-full truncate text-[13px] leading-5 font-medium">{card.name}</span>
              <span className="w-full truncate text-[12.5px] leading-4 text-muted-foreground">{kindLabel(card.kind)}</span>
            </button>
          ))}
        </div>
      );
  }

  return (
    <div className="grid h-full min-h-0 grid-cols-[220px_minmax(0,1fr)] bg-sheet font-ui text-foreground">
      <nav className="flex min-h-0 flex-col gap-1 border-r border-[var(--hairline)] bg-panel px-2 py-3">
        <SideItem icon={shellIcons.layoutGrid} label={tr('start.all_templates')} on={section === 'all'} onClick={() => choose('all')} />
        <SideItem icon={shellIcons.image} label={tr('start.examples')} count={catalog.examples.length} on={section === 'examples'} onClick={() => choose('examples')} />
        <SideItem icon={shellIcons.clock} label={tr('start.recent')} count={shelf.files.length} on={section === 'recent'} onClick={() => choose('recent')} />
        <SideItem icon={shellIcons.star} label={tr('start.mine')} count={mine.length} on={section === 'mine'} onClick={() => choose('mine')} />
        <span className="flex-1" />
        <button
          className={cn('flex h-8 w-full flex-none items-center gap-1 rounded-[7px] px-[10px] font-medium text-muted-foreground', BUTTON_TEXT, FADE, 'hover:bg-[var(--hover)]')}
          onClick={onSettings}
        >
          <Icon svg={shellIcons.settings} size={16} />
          {tr('start.settings')}
        </button>
      </nav>
      <main className="flex min-h-0 min-w-0 flex-col">
        <div className="flex-none px-8 pt-6">
          <span className="text-[13px] leading-5 font-semibold">{space}</span>
        </div>
        <header className="flex flex-none px-8 pt-3 pb-4">
          <div className="flex h-[46px] min-w-0 flex-1 items-center gap-4">
            <h1 className="min-w-0 truncate font-display text-[28px] leading-8 font-semibold">{titles[section]}</h1>
            <div className="flex min-w-[200px] flex-1 justify-end">
              <label className="flex h-7 w-full max-w-[380px] items-center gap-[3px] rounded-[8px] border border-[var(--hairline-strong)] bg-panel pr-2 pl-[7px] text-muted-foreground focus-within:border-[var(--accent)] focus-within:shadow-[0_0_0_2px_var(--accent-wash)]">
                <Icon svg={shellIcons.search} size={18} />
                <input
                  value={query}
                  onChange={(event) => setQuery(event.currentTarget.value)}
                  placeholder={searches[section]}
                  className="h-full min-w-0 flex-1 bg-transparent text-[13px] text-foreground outline-none placeholder:text-muted-foreground"
                />
              </label>
            </div>
            <button
              className={cn('flex h-7 flex-none items-center gap-[3.25px] rounded-[8px] border border-[var(--hairline-strong)] px-[11px]', CONTROL_TEXT, FADE, 'hover:bg-[var(--hover)]')}
              onClick={onImport}
            >
              <Icon svg={shellIcons.upload} size={15} />
              {tr('start.import')}
            </button>
          </div>
        </header>
        {shelf.failure && (
          <div className="flex-none px-8 pb-3">
            <Alert>
              <div className="flex flex-col gap-1">
                <AlertTitle className="text-[13px]">{shelf.failure.title}</AlertTitle>
                <AlertDescription>{shelf.failure.detail}</AlertDescription>
              </div>
              <button className="ml-auto self-start text-muted-foreground" aria-label={tr('shell.dismiss')} onClick={() => (shelf.failure = null)}>
                <Icon svg={shellIcons.close} size={15} />
              </button>
            </Alert>
          </div>
        )}
        <ScrollArea className="min-h-0 flex-1">
          <div className="flex flex-col px-8 pt-1 pb-12">{body}</div>
        </ScrollArea>
      </main>
      <Dialog open={removing !== null} onOpenChange={(shown) => !shown && setRemoving(null)}>
        <DialogContent className="w-[440px] gap-0 bg-panel">
          <div className="flex flex-col gap-2 px-5 pt-[21px]">
            <DialogTitle>{tr('start.remove_template_title')}</DialogTitle>
            <DialogDescription className="text-[13px] leading-5 text-muted-foreground">{tr('start.remove_template_detail', { name: removing?.name ?? '' })}</DialogDescription>
          </div>
          <footer className="flex justify-end gap-2 px-5 pt-6 pb-5">
            <DialogClose className="h-7 rounded-[8px] px-3 text-[12.5px] font-medium shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-[var(--hover)]">
              {tr('shell.cancel')}
            </DialogClose>
            <button
              className="h-7 rounded-[8px] bg-[var(--danger)] px-3 text-[12.5px] font-medium text-white transition-opacity duration-[120ms] hover:opacity-90"
              onClick={() => removing && remove(removing.index)}
            >
              {tr('start.remove_template')}
            </button>
          </footer>
        </DialogContent>
      </Dialog>
    </div>
  );
}
