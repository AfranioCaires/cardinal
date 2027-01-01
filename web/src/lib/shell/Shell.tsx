import { useEffect, useMemo, useRef, useState, type ChangeEvent } from 'react';
import { TooltipProvider } from '@/components/ui/tooltip';
import { openBoard, saveBoard, type Editor } from '../board/editor';
import { catalog as readCatalog, documentText, exampleText, importFile, open, readableExtensions, swatches, type Catalog, type Reader } from '../core';
import { Desk } from '../desk/Desk';
import type { Shelf } from '../files/shelf';
import type { Mode } from '../files/store';
import { kindLabel, tr } from '../i18n';
import { DocumentReader } from '../reader/DocumentReader';
import { Presenting } from '../reader/Presenting';
import { exportAs, ExportDialog } from './ExportDialog';
import { ImageDialog, type ImageFormat } from './ImageDialog';
import { Palette, type PaletteCommand } from './Palette';
import { SettingsDialog, type SettingsPage } from './SettingsDialog';
import { TitleBar, type Tab } from './TitleBar';
import { WideHome } from './WideHome';

/** A file open in a tab: a diagram on the desk, or a document or presentation to read. */
interface Opened {
  id: number;
  editor: Editor | null;
  reader: Reader | null;
}

const HOME = 'home';

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The diagram kinds' shortcuts on the desktop. */
const NEW_KEYS: Record<string, string[]> = { conceptual: ['Ctrl', 'N'], logical: ['Ctrl', 'Shift', 'N'] };

/** The desktop app on a wide screen: the title bar's tabs over the start screen or the open files. */
export function Shell({
  shelf,
  dark,
  mode,
  accent,
  language,
  wordsVersion,
  onMode,
  onAccent,
  onLanguage,
}: {
  shelf: Shelf;
  dark: boolean;
  mode: Mode;
  accent: string;
  language: string | null;
  wordsVersion: number;
  onMode: (mode: Mode) => void;
  onAccent: (accent: string) => void;
  onLanguage: (language: string | null) => void;
}) {
  const [opened, setOpened] = useState<Opened[]>([]);
  const openedNow = useRef(opened);
  openedNow.current = opened;
  const [homeTab, setHomeTab] = useState(false);
  const [active, setActive] = useState<string>(HOME);
  const activeNow = useRef(active);
  activeNow.current = active;
  const [palette, setPalette] = useState(false);
  const [settings, setSettings] = useState<SettingsPage | null>(null);
  const [exporting, setExporting] = useState<{ bytes: Uint8Array; model: string; title: string } | null>(null);
  const [image, setImage] = useState<{ bytes: Uint8Array; model: string; title: string; format: ImageFormat } | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const catalog: Catalog = useMemo(() => readCatalog(), [wordsVersion]);
  const accept = useMemo(() => readableExtensions().map((extension) => `.${extension}`).join(','), []);

  const current = opened.find((entry) => String(entry.id) === active);
  const currentFile = current ? shelf.find(current.id) : undefined;

  /** Keeps what the diagram in tab `id` changed in its file. */
  function keep(entry: Opened | undefined) {
    if (!entry?.editor || !entry.editor.dirty()) return;
    shelf.save(entry.id, saveBoard(entry.editor));
  }

  function keepAll() {
    for (const entry of openedNow.current) keep(entry);
  }

  function select(key: string) {
    keep(openedNow.current.find((entry) => String(entry.id) === activeNow.current));
    setActive(key);
  }

  /** Opens file `id` in a tab, or shows its tab when it is open already. */
  async function openFile(id: number) {
    const file = shelf.find(id);
    if (!file) return;
    if (openedNow.current.some((entry) => entry.id === id)) {
      select(String(id));
      return;
    }
    const bytes = new TextEncoder().encode(file.text);
    let entry: Opened;
    try {
      entry =
        file.kind === 'paper' || file.kind === 'presentation'
          ? { id, editor: null, reader: open(bytes) }
          : { id, editor: await openBoard(bytes, file.item), reader: null };
    } catch (error) {
      console.error(error);
      shelf.failure = { title: tr('phone.open_failed_name', { name: file.title }), detail: tr('phone.open_unreadable') };
      return;
    }
    keep(openedNow.current.find((other) => String(other.id) === activeNow.current));
    const next = [...openedNow.current, entry];
    openedNow.current = next;
    setOpened(next);
    if (activeNow.current === HOME) setHomeTab(false);
    setActive(String(id));
  }

  function closeTab(key: string) {
    const all = openedNow.current;
    if (key === HOME) {
      setHomeTab(false);
      const last = all[all.length - 1];
      setActive(last ? String(last.id) : HOME);
      return;
    }
    const at = all.findIndex((entry) => String(entry.id) === key);
    const entry = all[at];
    if (!entry) return;
    keep(entry);
    entry.editor?.free();
    entry.reader?.free();
    const next = all.filter((other) => other !== entry);
    openedNow.current = next;
    setOpened(next);
    if (activeNow.current === key) {
      const neighbour = next[Math.min(at, next.length - 1)];
      setActive(homeTab || !neighbour ? HOME : String(neighbour.id));
    }
  }

  function newTab() {
    keep(openedNow.current.find((entry) => String(entry.id) === activeNow.current));
    setHomeTab(true);
    setActive(HOME);
  }

  function start(id: number | null) {
    if (id !== null) void openFile(id);
  }

  function createKind(kind: string) {
    start(shelf.create(kind, kindLabel(kind)));
  }

  function fromText(make: () => string) {
    try {
      start(shelf.keep(make()));
    } catch (error) {
      shelf.failure = { title: tr('phone.save_failed'), detail: message(error) };
    }
  }

  async function picked(event: ChangeEvent<HTMLInputElement>) {
    const target = event.currentTarget;
    const files = Array.from(target.files ?? []);
    target.value = '';
    for (const file of files) {
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        if (file.name.toLowerCase().endsWith('.cardinal')) {
          start(shelf.adopt(file.name, bytes));
          continue;
        }
        for (const imported of importFile(file.name, bytes)) {
          for (const warning of imported.warnings) console.warn(file.name, warning);
          start(shelf.keep(imported.text));
        }
      } catch (error) {
        shelf.failure = { title: tr('phone.open_failed_name', { name: file.name }), detail: message(error) };
      }
    }
  }

  function exportDialog() {
    if (!current?.editor || !currentFile) return;
    setExporting({ bytes: saveBoard(current.editor), model: currentFile.item, title: currentFile.title });
  }

  function imageDialog(format: ImageFormat) {
    if (!current?.editor || !currentFile) return;
    setImage({ bytes: saveBoard(current.editor), model: currentFile.item, title: currentFile.title, format });
  }

  function exportNow(id: string, ext: string) {
    if (!current?.editor || !currentFile) return;
    exportAs(saveBoard(current.editor), currentFile.item, currentFile.title, { id, label: id, ext }).catch((error) => {
      shelf.failure = { title: tr('phone.save_failed'), detail: message(error) };
    });
  }

  /** Hands the desk a key as if it were pressed, so it runs the command and draws again. */
  function press(key: string, ctrl = false, shift = false) {
    window.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey: ctrl, shiftKey: shift }));
  }

  const commands: PaletteCommand[] = [];
  for (const kind of catalog.kinds) {
    commands.push({ id: `new:${kind.id}`, label: tr('palette.new_diagram_kind', { kind: kind.label }), keys: NEW_KEYS[kind.id], run: () => createKind(kind.id) });
  }
  commands.push({ id: 'open', label: tr('palette.open'), keys: ['Ctrl', 'O'], run: () => input.current?.click() });
  if (current?.editor) {
    commands.push(
      { id: 'save', label: tr('palette.save'), keys: ['Ctrl', 'S'], run: () => keep(current) },
      { id: 'save_as', label: tr('palette.save_as'), run: () => exportNow('cardinal', 'cardinal') },
      { id: 'export_png', label: tr('palette.export_png'), run: () => imageDialog('png') },
      { id: 'export_svg', label: tr('palette.export_svg'), run: () => imageDialog('svg') },
      { id: 'export', label: tr('menu.export_code'), run: exportDialog },
      { id: 'undo', label: tr('palette.undo'), keys: ['Ctrl', 'Z'], run: () => press('z', true) },
      { id: 'redo', label: tr('palette.redo'), keys: ['Ctrl', 'Shift', 'Z'], run: () => press('z', true, true) },
      { id: 'select_all', label: tr('palette.select_all'), keys: ['Ctrl', 'A'], run: () => press('a', true) },
      { id: 'delete', label: tr('palette.delete_selection'), keys: ['Del'], run: () => press('Delete') },
    );
  }
  if (current) commands.push({ id: 'close_tab', label: tr('palette.close_tab'), run: () => closeTab(String(current.id)) });
  commands.push({ id: 'theme', label: tr(dark ? 'palette.theme_to_light' : 'palette.theme_to_dark'), run: () => onMode(dark ? 'light' : 'dark') });
  for (const entry of ['light', 'dark', 'system'] as Mode[]) {
    commands.push({ id: `mode:${entry}`, label: tr('palette.theme_mode', { mode: tr(`themes.mode.${entry}`).toLowerCase() }), run: () => onMode(entry) });
  }
  for (const swatch of swatches(dark)) {
    commands.push({ id: `accent:${swatch.id}`, label: tr('palette.accent', { name: swatch.label }), run: () => onAccent(swatch.id) });
  }
  commands.push(
    { id: 'settings', label: tr('palette.settings'), keys: ['Ctrl', ','], run: () => setSettings('appearance') },
    { id: 'about', label: tr('palette.about'), run: () => setSettings('about') },
  );
  for (const example of catalog.examples) {
    commands.push({ id: `example:${example.id}`, label: tr('palette.template', { name: example.label }), run: () => fromText(() => exampleText(example.id)) });
  }
  for (const file of shelf.files) {
    commands.push({ id: `file:${file.id}`, label: tr('palette.open_recent', { name: file.title }), run: () => void openFile(file.id) });
  }

  useEffect(() => {
    // Capturing on the window runs before the desk's own keys, which would take these letters as tools.
    const shortcut = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
      const key = event.key.toLowerCase();
      const run = { k: () => setPalette((shown) => !shown), o: () => input.current?.click(), ',': () => setSettings('appearance'), s: () => keep(openedNow.current.find((entry) => String(entry.id) === activeNow.current)) }[key];
      if (!run || event.shiftKey) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      run();
    };
    window.addEventListener('keydown', shortcut, true);
    const hidden = () => {
      if (document.visibilityState === 'hidden') keepAll();
    };
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', keepAll);
    return () => {
      window.removeEventListener('keydown', shortcut, true);
      document.removeEventListener('visibilitychange', hidden);
      window.removeEventListener('pagehide', keepAll);
    };
  }, []);

  // Leaving the wide layout keeps every open diagram in its file and lets go of the editors.
  useEffect(
    () => () => {
      for (const entry of openedNow.current) {
        keep(entry);
        entry.editor?.free();
        entry.reader?.free();
      }
    },
    [],
  );

  const tabs: Tab[] = opened.map((entry) => {
    const file = shelf.find(entry.id);
    return {
      key: String(entry.id),
      chip: tr(`shell.chip.${file?.kind ?? ''}`),
      title: file?.title ?? '',
      dirty: entry.editor?.dirty() ?? false,
    };
  });
  if (homeTab) tabs.push({ key: HOME, chip: '', title: tr('shell.home_tab'), dirty: false, home: true });

  const titleBar = () => (
    <TitleBar
      tabs={tabs.map((tab) => (tab.key === active && current?.editor ? { ...tab, dirty: current.editor.dirty() } : tab))}
      active={active}
      onSelect={select}
      onClose={closeTab}
      onNew={newTab}
      onCommands={() => setPalette(true)}
    />
  );
  const bar = <header className="flex h-[44px] min-w-0 flex-none items-center border-b border-border bg-[var(--chrome)] px-3">{titleBar()}</header>;

  let body;
  if (current?.editor) {
    body = (
      <Desk
        key={current.id}
        editor={current.editor}
        dark={dark}
        onClose={() => closeTab(String(current.id))}
        onBackup={() => keep(current)}
        onCommands={() => setPalette(true)}
        onOpen={() => input.current?.click()}
        onSettings={() => setSettings('appearance')}
        titleBar={titleBar}
      />
    );
  } else if (current?.reader && currentFile?.kind === 'paper') {
    body = (
      <div className="flex h-full flex-col">
        {bar}
        <div className="min-h-0 flex-1">
          <DocumentReader key={current.id} reader={current.reader} paper={currentFile.item} title={currentFile.title} dark={dark} onBack={() => closeTab(String(current.id))} />
        </div>
      </div>
    );
  } else if (current?.reader && currentFile) {
    body = (
      <div className="flex h-full flex-col">
        {bar}
        <div className="min-h-0 flex-1">
          <Presenting key={current.id} reader={current.reader} presentation={currentFile.item} dark={dark} onClose={() => closeTab(String(current.id))} />
        </div>
      </div>
    );
  } else {
    body = (
      <div className="flex h-full flex-col">
        {bar}
        <div className="min-h-0 flex-1">
          <WideHome
            catalog={catalog}
            shelf={shelf}
            dark={dark}
            onKind={createKind}
            onExample={(id) => fromText(() => exampleText(id))}
            onDocument={(slug) => fromText(() => documentText(slug))}
            onFile={(id) => void openFile(id)}
            onImport={() => input.current?.click()}
            onSettings={() => setSettings('appearance')}
          />
        </div>
      </div>
    );
  }

  return (
    <TooltipProvider>
      <input ref={input} type="file" multiple accept={accept} hidden onChange={picked} />
      <div className="h-full bg-background font-['Inter','Geist',system-ui,sans-serif] text-[13px] text-foreground">{body}</div>
      <Palette open={palette} commands={commands} onOpenChange={setPalette} />
      <SettingsDialog
        open={settings !== null}
        page={settings ?? 'appearance'}
        mode={mode}
        accent={accent}
        language={language}
        dark={dark}
        onOpenChange={(shown) => !shown && setSettings(null)}
        onPage={setSettings}
        onMode={onMode}
        onAccent={onAccent}
        onLanguage={onLanguage}
      />
      <ImageDialog
        open={image !== null}
        bytes={image?.bytes ?? null}
        model={image?.model ?? ''}
        title={image?.title ?? ''}
        format={image?.format ?? 'png'}
        onOpenChange={(shown) => !shown && setImage(null)}
        onFailed={(error) => {
          setImage(null);
          shelf.failure = { title: tr('phone.save_failed'), detail: message(error) };
        }}
      />
      <ExportDialog
        open={exporting !== null}
        bytes={exporting?.bytes ?? null}
        model={exporting?.model ?? ''}
        title={exporting?.title ?? ''}
        onOpenChange={(shown) => !shown && setExporting(null)}
        onFailed={(error) => {
          setExporting(null);
          shelf.failure = { title: tr('phone.save_failed'), detail: message(error) };
        }}
      />
    </TooltipProvider>
  );
}
