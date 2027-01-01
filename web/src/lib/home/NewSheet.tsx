import { useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Sheet } from '@/components/sheet';
import type { Shelf } from '../files/shelf';
import { shortLabel, tr } from '../i18n';
import { FileSign } from './FileSign';
import * as icons from './icons';
import { Picture } from './Picture';

/** The sheets over the list of files: a little room under their content, and the top of the screen left in view. */
export const LIST_SHEET = 'pb-[calc(env(safe-area-inset-bottom)+8px)] max-h-[calc(100dvh-env(safe-area-inset-top)-24px)]';

/**
 * The first example of each kind, as the GPUI phone app pictures its tiles: written from the desktop's templates
 * (crates/cardinal/src/templates.rs), the board of a retrospective for the whiteboard and the "Document" example
 * for documents.
 */
const STARTERS = import.meta.glob<string>('./starters/*.cardinal', { query: '?raw', import: 'default', eager: true });

function starter(name: string): string | undefined {
  return STARTERS[`./starters/${name}.cardinal`];
}

/** The kinds offered first, the ones that read well on a phone. */
const KINDS = ['flowchart', 'system_design', 'mind_map', 'sequence', 'free', 'c4', 'state', 'bpmn', 'org_chart'];

/** Every kind by its category, in the order of the desktop's start screen (crates/cardinal/src/kinds.rs). */
const CATEGORIES: [string, string[]][] = [
  ['start.category.data', ['conceptual', 'logical', 'document']],
  ['start.category.uml', ['class', 'use_case', 'sequence', 'state']],
  ['start.category.architecture', ['system_design', 'network', 'c4']],
  ['start.category.screens', ['wireframe']],
  ['start.category.structure', ['org_chart', 'tree', 'mind_map']],
  ['start.category.process', ['flowchart', 'activity', 'dfd', 'event_storming', 'bpmn']],
  ['start.category.planning', ['wbs']],
  ['start.category.free', ['free', 'excalidraw']],
];

function Tile({ label, onPick, children }: { label: string; onPick: () => void; children: ReactNode }) {
  return (
    <button className="group flex min-w-0 flex-col gap-1.5 rounded-md text-foreground [-webkit-tap-highlight-color:transparent]" aria-label={label} onClick={onPick}>
      <span className="grid h-[76px] w-full place-items-center overflow-hidden rounded-md bg-[var(--sheet)] shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] group-active:bg-recessed">
        {children}
      </span>
      <span className="w-full truncate pb-1.5 text-center text-[13px] leading-[18px]">{label}</span>
    </button>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className="m-0 text-[13px] leading-[18px] font-normal text-muted-foreground">{title}</h3>
      <div className="grid grid-cols-3 gap-2">{children}</div>
    </section>
  );
}

/** What a new file can be: the diagrams that read well on a phone, a document, slides, or every kind. */
export function NewSheet({
  shelf,
  dark,
  onClose,
  onCreated,
}: {
  shelf: Shelf;
  dark: boolean;
  onClose: () => void;
  onCreated: (id: number | null) => void;
}) {
  const [all, setAll] = useState(false);
  const start = (kind: string, name: string) => onCreated(shelf.create(kind, name));
  const kindTile = (kind: string) => {
    const text = starter(kind);
    return (
      <Tile key={kind} label={shortLabel(kind)} onPick={() => start(kind, shortLabel(kind))}>
        {text && <Picture text={text} dark={dark} width={92} height={60} margin={4} />}
      </Tile>
    );
  };
  const documentText = starter('document');

  return (
    <Sheet title={all ? tr('phone.all_kinds') : tr('phone.new')} onBack={all ? () => setAll(false) : undefined} onClose={onClose} className={LIST_SHEET}>
      <div className="flex flex-col gap-3 px-4">
        {all ? (
          CATEGORIES.map(([label, kinds]) => (
            <Section key={label} title={tr(label)}>
              {kinds.map(kindTile)}
            </Section>
          ))
        ) : (
          <>
            <Section title={tr('phone.diagrams')}>{KINDS.map(kindTile)}</Section>
            <Section title={tr('phone.writing')}>
              <Tile label={tr('phone.document')} onPick={() => start('paper', tr('paper.untitled'))}>
                {documentText ? <Picture text={documentText} dark={dark} width={92} height={60} margin={4} /> : <FileSign kind="paper" />}
              </Tile>
              <Tile label={tr('phone.presentation')} onPick={() => start('presentation', tr('slides.untitled'))}>
                <FileSign kind="presentation" width={64} />
              </Tile>
              <Tile label={tr('phone.all_kinds')} onPick={() => setAll(true)}>
                <Icon svg={icons.grid} size={24} className="text-muted-foreground" />
              </Tile>
            </Section>
          </>
        )}
      </div>
    </Sheet>
  );
}
