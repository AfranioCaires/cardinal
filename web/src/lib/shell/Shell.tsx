import { useEffect, useMemo, useRef, useState, type ChangeEvent, type ReactNode } from 'react';
import { TooltipProvider } from '@/components/ui/tooltip';
import { openBoard, saveBoard, type Editor } from '../board/editor';
import { actionOf, catalog as readCatalog, keysOf, documentText, exampleText, exportImage, importFile, open, primaryAction, readableExtensions, swatches, templateAdded, templateFile, type Catalog, type Reader } from '../core';
import { Desk } from '../desk/Desk';
import type { Shelf } from '../files/shelf';
import { saveEntry, saveSetting, storedEntry, storedSetting, type Mode } from '../files/store';
import { kindLabel, tr } from '../i18n';
import { WideReader } from '../reader/WideReader';
import { openWriter, type Writer } from '../paper/writer';
import { openDeck, type Deck } from '../slides/deck';
import { exportAs, ExportDialog } from './ExportDialog';
import { ImageDialog, type ImageFormat } from './ImageDialog';
import { Palette, type PaletteCommand } from './Palette';
import { SettingsDialog, type SettingsPage } from './SettingsDialog';
import { SpaceNameDialog, spaceName, TEMPLATES } from './Space';
import { barButton, TitleBar, type Tab } from './TitleBar';
import { WideHome } from './WideHome';

/** A file open in a tab: a diagram on the desk, a document being written, or a presentation to read. */
interface Opened {
  id: number;
  editor: Editor | null;
  reader: Reader | null;
  writer: Writer | null;
  /** The presentation being edited, beside the reader that shows it. */
  deck?: Deck | null;
  /** The diagram, document or presentation of the file the tab shows, when it is not the one the file opens on. */
  item?: string;
}

/** How long a document rests after a change before it is kept, in milliseconds. */
const KEEP_AFTER = 1500;

const HOME = 'home';

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The diagram kinds' shortcuts on the desktop. */
const NEW_KEYS: Record<string, string[]> = { conceptual: ['Ctrl', 'N'], logical: ['Ctrl', 'Shift', 'N'] };

/** `key` counted for `n`, in the catalog's `.one` or `.other` form. */
function counted(key: string, n: number, args: Record<string, string | number> = {}): string {
  return tr(`${key}.${n === 1 ? 'one' : 'other'}`, { n, ...args });
}

/** The ids of the elements selected in `editor`. */
function selectionOf(editor: Editor): number[] {
  try {
    return JSON.parse(editor.selected());
  } catch (error) {
    console.error(error);
    return [];
  }
}

/** Prints `svg` through the browser's print dialog, where it can also be saved as PDF. */
function printSvg(svg: string, title: string) {
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;width:0;height:0;border:0;visibility:hidden';
  document.body.append(frame);
  const page = frame.contentDocument;
  if (!page || !frame.contentWindow) return frame.remove();
  page.title = title;
  page.body.style.margin = '0';
  page.body.innerHTML = svg;
  const drawing = page.body.querySelector('svg');
  drawing?.setAttribute('style', 'width:100%;height:auto');
  frame.contentWindow.addEventListener('afterprint', () => frame.remove());
  frame.contentWindow.print();
}

/** The desktop app on a wide screen: the title bar's tabs over the start screen or the open files. */
export function Shell({
  shelf,
  dark,
  mode,
  family,
  accent,
  language,
  wordsVersion,
  onMode,
  onFamily,
  onAccent,
  onLanguage,
}: {
  shelf: Shelf;
  dark: boolean;
  mode: Mode;
  family: string;
  accent: string;
  language: string | null;
  wordsVersion: number;
  onMode: (mode: Mode) => void;
  onFamily: (family: string, mode: Mode) => void;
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
  const [image, setImage] = useState<{ bytes: Uint8Array; model: string; title: string; format: ImageFormat; selection: number[] } | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [space, setSpace] = useState(spaceName);
  /** A short message over the window, as the desktop's status line says it: what an import brought. */
  const [notice, setNotice] = useState<string | null>(null);
  const [dropping, setDropping] = useState(false);
  /** Bumped when a preference the shell reads changed in the settings. */
  const [, setPrefsVersion] = useState(0);
  const deskControl = useRef<((name: string, arg?: string) => string | undefined) | null>(null);
  const deskPictures = useRef<((files: globalThis.File[]) => void) | null>(null);
  /** The open document's Ctrl+K: it links the selected words, and says whether it did. */
  const paperLink = useRef<(() => boolean) | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const catalog: Catalog = useMemo(() => readCatalog(), [wordsVersion]);
  const accept = useMemo(() => readableExtensions().map((extension) => `.${extension}`).join(','), []);

  const current = opened.find((entry) => String(entry.id) === active);
  const currentFile = current ? shelf.find(current.id) : undefined;

  /** Keeps what the diagram or the document in tab `id` changed in its file. */
  function keep(entry: Opened | undefined) {
    const text = entry?.writer ?? entry?.deck;
    if (entry && text?.dirty()) {
      try {
        shelf.save(entry.id, text.save());
        text.saved();
      } catch (error) {
        shelf.failure = { title: tr('phone.save_failed'), detail: message(error) };
      }
      return;
    }
    if (!entry?.editor || !entry.editor.dirty()) return;
    shelf.save(entry.id, saveBoard(entry.editor));
  }

  const keepTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  /** Keeps the document in tab `id` once it rests, unless backups are off. */
  function edited(id: number) {
    if (keepTimer.current) clearTimeout(keepTimer.current);
    if (storedSetting('autosave_off', false)) return;
    keepTimer.current = setTimeout(() => keep(openedNow.current.find((entry) => entry.id === id)), KEEP_AFTER);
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
        file.kind === 'paper'
          ? { id, editor: null, reader: null, writer: openWriter(bytes, file.item) }
          : file.kind === 'presentation'
            ? { id, editor: null, reader: open(bytes), writer: null, deck: openDeck(bytes, file.item) }
            : { id, editor: await openBoard(bytes, file.item), reader: null, writer: null };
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

  /** Shows diagram, document or presentation `item` of file `id` in its tab instead of what the tab showed, as the
   * desk's project panel, a link or the Properties panel's Open asks. */
  async function openItem(id: number, item: string, kind: string) {
    const was = openedNow.current.find((entry) => entry.id === id);
    if (!was) return;
    keep(was);
    const file = shelf.find(id);
    if (!file) return;
    const bytes = new TextEncoder().encode(file.text);
    let entry: Opened;
    try {
      entry =
        kind === 'paper'
          ? { id, editor: null, reader: null, writer: openWriter(bytes, item), item }
          : kind === 'presentation'
            ? { id, editor: null, reader: open(bytes), writer: null, deck: openDeck(bytes, item), item }
            : { id, editor: await openBoard(bytes, item), reader: null, writer: null, item };
    } catch (error) {
      console.error(error);
      shelf.failure = { title: tr('phone.open_failed_name', { name: file.title }), detail: tr('phone.open_unreadable') };
      return;
    }
    was.editor?.free();
    was.reader?.free();
    was.writer?.free();
    was.deck?.free();
    const next = openedNow.current.map((other) => (other === was ? entry : other));
    openedNow.current = next;
    setOpened(next);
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
    entry.writer?.free();
    entry.deck?.free();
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

  function say(text: string) {
    setNotice(text);
  }

  /** Opens `files`, each in a tab: Cardinal files as they are, the others read by the core, saying what came in. */
  async function openFiles(files: globalThis.File[]) {
    for (const file of files) {
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        if (file.name.toLowerCase().endsWith('.cardinal')) {
          start(shelf.adopt(file.name, bytes));
          continue;
        }
        for (const imported of importFile(file.name, bytes)) {
          start(shelf.keep(imported.text));
          if (!imported.label) continue;
          say(
            imported.warnings.length > 0
              ? counted('workspace.imported_with_warnings', imported.warnings.length, { label: imported.label })
              : tr('workspace.imported', { label: imported.label }),
          );
        }
      } catch (error) {
        shelf.failure = { title: tr('phone.open_failed_name', { name: file.name }), detail: message(error) };
      }
    }
  }

  async function picked(event: ChangeEvent<HTMLInputElement>) {
    const target = event.currentTarget;
    const files = Array.from(target.files ?? []);
    target.value = '';
    await openFiles(files);
  }

  /** Saves the diagram open, or what is selected of it, as one of the user's templates. */
  function saveTemplate() {
    if (!current?.editor || !currentFile) return;
    try {
      const [list, name] = templateAdded(storedEntry(TEMPLATES) ?? '', saveBoard(current.editor), currentFile.item, selectionOf(current.editor));
      saveEntry(TEMPLATES, list);
      say(tr('start.template_saved', { name }));
    } catch (error) {
      say(tr('start.template_save_failed', { error: message(error) }));
    }
  }

  /** Opens a new file made from the user's template `index` of `list`. */
  function fromTemplate(list: string, index: number, name: string) {
    fromText(() => templateFile(list, index));
    say(tr('workspace.new_from_template', { name }));
  }

  /** Prints the diagram open, drawn as its image export is, through the browser: its dialog also saves a PDF. */
  function printDiagram() {
    if (!current?.editor || !currentFile) return;
    try {
      printSvg(exportImage(saveBoard(current.editor), currentFile.item, { only: [], transparent: false, embed: false }), currentFile.title);
    } catch (error) {
      shelf.failure = { title: tr('phone.save_failed'), detail: message(error) };
    }
  }

  function run(name: string) {
    deskControl.current?.(name);
  }

  function exportDialog() {
    if (!current?.editor || !currentFile) return;
    setExporting({ bytes: saveBoard(current.editor), model: currentFile.item, title: currentFile.title });
  }

  function imageDialog(format: ImageFormat) {
    if (!current?.editor || !currentFile) return;
    setImage({ bytes: saveBoard(current.editor), model: currentFile.item, title: currentFile.title, format, selection: selectionOf(current.editor) });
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
  const primary = current?.editor && currentFile ? primaryAction(currentFile.kind) : '';
  if (current?.editor) {
    const panels: string[] = JSON.parse(current.editor.side_panels());
    const primaryLabel = primary ? deskControl.current?.('primary_label') : undefined;
    if (primaryLabel) commands.push({ id: 'primary', label: primaryLabel, run: () => run('primary') });
    if (panels.includes('check')) {
      const relational = currentFile?.kind === 'conceptual' || currentFile?.kind === 'logical';
      commands.push({ id: 'check', label: tr(relational ? 'palette.check_model' : 'palette.check_diagram'), run: () => run('panel:check') });
    }
    const items: { row: string; id: string; label: string; kind: string; open: boolean }[] = JSON.parse(current.editor.project_rows());
    for (const row of items) {
      if (row.row !== 'item' || row.open) continue;
      const kind = row.kind === 'paper' || row.kind === 'presentation' ? row.kind : 'model';
      commands.push({ id: `go:${row.id}`, label: tr('palette.go_to_model', { name: row.label }), run: () => void openItem(current.id, row.id, kind) });
    }
    if (panels.includes('text')) commands.push({ id: 'text', label: tr('palette.edit_as_text'), run: () => run('panel:text') });
    commands.push({ id: 'find', label: tr('palette.find'), keys: ['Ctrl', 'F'], run: () => run('find') });
    commands.push({ id: 'replace', label: tr('palette.find_replace'), keys: ['Ctrl', 'H'], run: () => run('replace') });
    const views: { id: string; name: string; on: boolean }[] = JSON.parse(deskControl.current?.('views') ?? '[]');
    for (const view of views) commands.push({ id: `view:${view.id}`, label: tr('palette.view', { name: view.name }), run: () => deskControl.current?.('view', view.id) });
    if (views.some((view) => view.on)) {
      commands.push({ id: 'wholeDiagram', label: tr('palette.show_whole_diagram'), run: () => deskControl.current?.('view', '') });
      commands.push({ id: 'removeView', label: tr('palette.remove_view'), run: () => run('removeView') });
    }
    commands.push({ id: 'compare', label: tr('palette.compare'), run: () => run('compare') });
    commands.push({ id: 'project_panel', label: tr('palette.project_panel'), keys: keysOf('ProjectPanel').split(' '), run: () => run('project') });
    const floating = storedSetting('floating_tools', false);
    commands.push({ id: 'floating_tools', label: tr(floating ? 'palette.tool_rail' : 'palette.floating_tools'), run: () => saveSetting('floating_tools', !floating || undefined) });
    if (panels.includes('comments')) commands.push({ id: 'comments', label: tr('palette.comments'), run: () => run('panel:comments') });
    if (panels.includes('sql')) commands.push({ id: 'sql', label: tr('settings.keys.sql_panel'), run: () => run('panel:sql') });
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
      { id: 'organize', label: tr('palette.organize'), keys: ['Ctrl', 'L'], run: () => run('organize') },
      { id: 'new_view', label: tr('palette.new_view'), run: () => run('newView') },
      { id: 'save_template', label: tr('menu.save_template'), run: saveTemplate },
      { id: 'print', label: tr('palette.print'), run: printDiagram },
      { id: 'export_pdf', label: tr('palette.export_pdf'), run: printDiagram },
    );
  }
  const meter = storedSetting('frame_meter', false);
  commands.push({ id: 'frame_meter', label: tr(meter ? 'palette.hide_frame_meter' : 'palette.show_frame_meter'), keys: keysOf('FrameMeter').split(' '), run: () => saveSetting('frame_meter', !meter || undefined) });
  commands.push({ id: 'space_rename', label: tr('menu.space_rename'), run: () => setRenaming(true) });
  if (current) commands.push({ id: 'close_tab', label: tr('palette.close_tab'), run: () => closeTab(String(current.id)) });
  commands.push({ id: 'theme', label: tr(dark ? 'palette.theme_to_light' : 'palette.theme_to_dark'), run: () => onMode(dark ? 'light' : 'dark') });
  for (const entry of ['light', 'dark', 'system'] as Mode[]) {
    commands.push({ id: `mode:${entry}`, label: tr('palette.theme_mode', { mode: tr(`themes.mode.${entry}`).toLowerCase() }), run: () => onMode(entry) });
  }
  for (const swatch of swatches(family, dark)) {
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
      const runs: Record<string, () => void> = {
        Palette: () => {
          if (!paperLink.current?.()) setPalette((shown) => !shown);
        },
        OpenFile: () => input.current?.click(),
        OpenSettings: () => setSettings('appearance'),
        Save: () => keep(openedNow.current.find((entry) => String(entry.id) === activeNow.current)),
        Organize: () => deskControl.current?.('organize'),
      };
      const run = runs[actionOf(event, 'Workspace')];
      if (!run) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      run();
    };
    window.addEventListener('keydown', shortcut, true);
    // Files dropped on the window or pasted open as the Open button's do; pasted text stays the desk's. Images
    // dropped or pasted on an open diagram go in as pictures instead.
    const received = (files: globalThis.File[]) => {
      const insert = deskPictures.current;
      const images = insert ? files.filter((file) => file.type.startsWith('image/')) : [];
      if (insert && images.length > 0) insert(images);
      void openFiles(files.filter((file) => !images.includes(file)));
    };
    const carries = (event: DragEvent) => event.dataTransfer?.types.includes('Files') ?? false;
    const over = (event: DragEvent) => {
      if (!carries(event)) return;
      event.preventDefault();
      setDropping(true);
    };
    const leave = (event: DragEvent) => {
      if (event.relatedTarget === null) setDropping(false);
    };
    const drop = (event: DragEvent) => {
      setDropping(false);
      if (!carries(event)) return;
      event.preventDefault();
      received(Array.from(event.dataTransfer?.files ?? []));
    };
    const paste = (event: ClipboardEvent) => {
      const files = Array.from(event.clipboardData?.files ?? []);
      if (files.length === 0) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      received(files);
    };
    window.addEventListener('dragover', over);
    window.addEventListener('dragleave', leave);
    window.addEventListener('drop', drop);
    window.addEventListener('paste', paste, true);
    const hidden = () => {
      if (document.visibilityState === 'hidden') keepAll();
    };
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', keepAll);
    return () => {
      window.removeEventListener('keydown', shortcut, true);
      window.removeEventListener('dragover', over);
      window.removeEventListener('dragleave', leave);
      window.removeEventListener('drop', drop);
      window.removeEventListener('paste', paste, true);
      document.removeEventListener('visibilitychange', hidden);
      window.removeEventListener('pagehide', keepAll);
    };
  }, []);

  useEffect(() => {
    if (notice === null) return;
    const timer = setTimeout(() => setNotice(null), 6000);
    return () => clearTimeout(timer);
  }, [notice]);

  // Leaving the wide layout keeps every open diagram in its file and lets go of the editors.
  useEffect(
    () => () => {
      for (const entry of openedNow.current) {
        keep(entry);
        entry.editor?.free();
        entry.reader?.free();
        entry.writer?.free();
        entry.deck?.free();
      }
    },
    [],
  );

  const tabs: Tab[] = opened.map((entry) => {
    const file = shelf.find(entry.id);
    return {
      key: String(entry.id),
      chip: entry.writer
        ? tr('shell.chip.paper')
        : entry.deck
          ? tr('shell.chip.presentation')
          : (entry.editor?.chip() ?? tr(`shell.chip.${file?.kind ?? ''}`)),
      title: file?.title ?? '',
      dirty: entry.editor?.dirty() ?? entry.writer?.dirty() ?? false,
    };
  });
  if (homeTab) tabs.push({ key: HOME, chip: '', title: tr('shell.home_tab'), dirty: false, home: true });

  const titleBar = (extra?: ReactNode) => {
    const primaryLabel = primary ? deskControl.current?.('primary_label') : undefined;
    return (
    <TitleBar
      tabs={tabs.map((tab) => (tab.key === active && current?.editor ? { ...tab, dirty: current.editor.dirty() } : tab))}
      active={active}
      onSelect={select}
      onClose={closeTab}
      onNew={newTab}
      onCommands={() => setPalette(true)}
      space={space}
      onRenameSpace={() => setRenaming(true)}
      actions={
        extra ??
        (primaryLabel && (
          <button
            className={barButton(true)}
            title="Ctrl Enter"
            onClick={() => run('primary')}
          >
            {primaryLabel}
          </button>
        ))
      }
    />
    );
  };
  const bar = <header className="flex h-[44px] min-w-0 flex-none items-center border-b border-border bg-[var(--chrome)] px-3">{titleBar()}</header>;

  // The open Desk fills these again as it renders; without one they must not reach a closed diagram.
  deskControl.current = null;
  deskPictures.current = null;
  paperLink.current = null;
  let body;
  if (current?.editor) {
    body = (
      <Desk
        key={`${current.id}/${current.item ?? ''}`}
        editor={current.editor}
        dark={dark}
        onClose={() => closeTab(String(current.id))}
        onItem={(item, kind) => void openItem(current.id, item, kind)}
        onCommands={() => setPalette(true)}
        onOpen={() => input.current?.click()}
        onSettings={() => setSettings('appearance')}
        onBackup={storedSetting('autosave_off', false) ? undefined : () => keep(current)}
        titleBar={titleBar}
        control={deskControl}
        pictures={deskPictures}
      />
    );
  } else if ((current?.reader || current?.writer) && currentFile) {
    const shown = current.writer ?? current.reader;
    body = shown && (
      <WideReader
        key={`${current.id}/${current.item ?? ''}`}
        reader={shown}
        writer={current.writer}
        deck={current.deck}
        onEdited={() => edited(current.id)}
        onOpenItem={(item, kind) => void openItem(current.id, item, kind)}
        link={paperLink}
        item={current.item ?? currentFile.item}
        kind={current.writer ? 'paper' : 'presentation'}
        title={currentFile.title}
        dark={dark}
        bar={titleBar}
      />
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
            space={space}
            onTemplate={fromTemplate}
          />
        </div>
      </div>
    );
  }

  return (
    <TooltipProvider>
      <input ref={input} type="file" multiple accept={accept} hidden onChange={picked} />
      <div className="h-full bg-background font-['Inter','Geist',system-ui,sans-serif] text-[13px] text-foreground">{body}</div>
      {dropping && <div className="pointer-events-none fixed inset-0 z-40 shadow-[inset_0_0_0_2px_var(--accent)]" aria-hidden />}
      {notice && (
        <div
          role="status"
          className="fixed bottom-10 left-1/2 z-50 flex max-w-[560px] -translate-x-1/2 items-center rounded-[10px] bg-[var(--floating)] px-3 py-2 text-[12.5px] leading-4 shadow-[var(--float-shadow),inset_0_0_0_1px_var(--hairline)]"
        >
          {notice}
        </div>
      )}
      <Palette open={palette} commands={commands} onOpenChange={setPalette} />
      <SettingsDialog
        open={settings !== null}
        page={settings ?? 'appearance'}
        mode={mode}
        family={family}
        accent={accent}
        language={language}
        dark={dark}
        onOpenChange={(shown) => !shown && setSettings(null)}
        onPage={setSettings}
        onMode={onMode}
        onFamily={onFamily}
        onAccent={onAccent}
        onLanguage={onLanguage}
        onChange={() => setPrefsVersion((count) => count + 1)}
      />
      <SpaceNameDialog
        open={renaming}
        name={space}
        onOpenChange={setRenaming}
        onRename={(name) => {
          setSpace(name);
          setRenaming(false);
        }}
      />
      <ImageDialog
        open={image !== null}
        bytes={image?.bytes ?? null}
        model={image?.model ?? ''}
        title={image?.title ?? ''}
        format={image?.format ?? 'png'}
        selection={image?.selection ?? []}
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
