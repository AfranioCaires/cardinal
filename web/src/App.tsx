import { useEffect, useRef, useState, type ChangeEvent } from 'react';
import { Board } from './lib/board/Board';
import { Desk } from './lib/desk/Desk';
import { openBoard, saveBoard, type Editor } from './lib/board/editor';
import { accentId, languageFor, load, open, setTheme, themeAccent, useLanguage, type Reader } from './lib/core';
import { Shelf, useShelf, type File } from './lib/files/shelf';
import { saveAccent, saveFamily, saveLanguage, saveMode, storedAccent, storedFamily, storedLanguage, storedMode, takeGpuiAutosaves, type Mode } from './lib/files/store';
import { Home } from './lib/home/Home';
import { setWords, tr } from './lib/i18n';
import { DocumentReader } from './lib/reader/DocumentReader';
import { Presenting } from './lib/reader/Presenting';
import { Settings, type Page } from './lib/settings/Settings';
import { Shell } from './lib/shell/Shell';

type Screen =
  | { name: 'home' }
  | { name: 'settings'; page: Page }
  | { name: 'board'; id: number }
  | { name: 'document'; id: number; paper: string }
  | { name: 'present'; id: number; presentation: string };

const scheme = matchMedia('(prefers-color-scheme: dark)');
/** A window this wide holds the desktop editor's rail, canvas and inspector; a narrower one gets the phone board. */
const roomy = matchMedia('(min-width: 900px)');
const shelf = new Shelf();

/** The reader of the file shown, opened again only when another file is shown. */
let reader: Reader | null = null;
let readerOf = -1;

function readerFor(file: File): Reader | null {
  if (reader && readerOf === file.id) return reader;
  try {
    const next = open(new TextEncoder().encode(file.text));
    reader?.free();
    reader = next;
    readerOf = file.id;
    return next;
  } catch (error) {
    console.error(error);
    return null;
  }
}

function presentationOf(file: File): string | null {
  const opened = readerFor(file);
  if (!opened) return null;
  const presentations: { id: string }[] = JSON.parse(opened.presentations());
  return presentations[0]?.id ?? null;
}

export function App() {
  useShelf(shelf);
  const [mode, setModeState] = useState<Mode>(storedMode);
  const [systemDark, setSystemDark] = useState(scheme.matches);
  const [wide, setWide] = useState(roomy.matches);
  const [language, setLanguageState] = useState<string | null>(storedLanguage);
  /** The accent chosen in the settings, as stored; the core names it once it has loaded. */
  const [accent, setAccentState] = useState(storedAccent);
  /** The theme family chosen in the settings, as stored; the core names it once it has loaded. */
  const [family, setFamilyState] = useState(storedFamily);
  /** The stylesheet tokens the theme last changed, to put back before the next one. */
  const themed = useRef<string[]>([]);
  /** Counts the times the words changed, so the screens are drawn again in the new language. */
  const [wordsVersion, setWordsVersion] = useState(0);
  /** The screens walked through, the one shown last; the browser's back button steps back through them. */
  const [screens, setScreens] = useState<Screen[]>([{ name: 'home' }]);
  const screensNow = useRef(screens);
  screensNow.current = screens;
  const input = useRef<HTMLInputElement>(null);
  /** The diagram open on the board, with the file it came from. */
  const [editor, setEditor] = useState<Editor | null>(null);
  const editing = useRef<{ editor: Editor; id: number } | null>(null);
  const ready = useRef(false);

  const dark = mode === 'dark' || (mode === 'system' && systemDark);
  const screen = screens[screens.length - 1] ?? { name: 'home' };
  const shown = 'id' in screen ? shelf.find(screen.id) : undefined;

  useEffect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  }, [dark]);

  // The theme family and accent recolour the tokens the stylesheet holds for the default theme, which is left as the
  // stylesheet has it; the core draws the diagrams in them too.
  useEffect(() => {
    if (!ready.current) return;
    const root = document.documentElement.style;
    for (const name of themed.current) root.removeProperty(name);
    const tokens = setTheme(family, accent, dark);
    for (const [name, value] of tokens) root.setProperty(name, value);
    themed.current = tokens.map(([name]) => name);
  }, [family, accent, dark, wordsVersion]);

  function applyLanguage(code: string | null) {
    const chosen = code ?? languageFor(navigator.language);
    setWords(useLanguage(chosen));
    document.documentElement.lang = chosen;
    setWordsVersion((version) => version + 1);
  }

  function go(next: Screen) {
    const depth = screensNow.current.length + 1;
    setScreens((all) => [...all, next]);
    history.pushState({ depth }, '');
  }

  /** Goes back to the screen before, through the browser's history so its back button stays in step. */
  function back() {
    if (screensNow.current.length > 1) history.back();
  }

  /** Closes the board, keeping what it changed in its file. */
  function leave() {
    const open = editing.current;
    if (!open) return;
    if (open.editor.dirty()) shelf.save(open.id, saveBoard(open.editor));
    open.editor.free();
    editing.current = null;
    setEditor(null);
  }

  /** Opens diagram `model` of file `id` on the board. */
  async function openDiagram(id: number, model: string) {
    const file = shelf.find(id);
    if (!file) return;
    try {
      const opened = await openBoard(new TextEncoder().encode(file.text), model);
      editing.current?.editor.free();
      editing.current = { editor: opened, id };
      setEditor(opened);
      go({ name: 'board', id });
    } catch (error) {
      console.error(error);
      shelf.failure = { title: tr('phone.open_failed_name', { name: file.title }), detail: tr('phone.open_unreadable') };
    }
  }

  /** Opens file `id` on the screen its kind has: a document to read, slides to show, or a diagram. */
  function openFile(id: number) {
    const file = shelf.find(id);
    if (!file) return;
    if (file.kind === 'paper') go({ name: 'document', id, paper: file.item });
    else if (file.kind === 'presentation') go({ name: 'present', id, presentation: file.item });
    else void openDiagram(id, file.item);
  }

  async function picked(event: ChangeEvent<HTMLInputElement>) {
    const target = event.currentTarget;
    const file = target.files?.[0];
    target.value = '';
    if (!file) return;
    const id = shelf.adopt(file.name, new Uint8Array(await file.arrayBuffer()));
    if (id !== null) openFile(id);
  }

  function setMode(next: Mode) {
    setModeState(next);
    saveMode(next);
  }

  function setLanguage(code: string | null) {
    setLanguageState(code);
    saveLanguage(code);
    applyLanguage(code);
    back();
  }

  function setAccent(next: string) {
    setAccentState(next);
    saveAccent(next);
  }

  /** Picks theme family `next` in `nextMode`, keeping the accent when the family has it, as the desktop does. */
  function setFamily(next: string, nextMode: Mode) {
    setFamilyState(next);
    saveFamily(next);
    setAccent(themeAccent(next, accent));
    setMode(nextMode);
  }

  useEffect(() => {
    const follow = () => setSystemDark(scheme.matches);
    scheme.addEventListener('change', follow);
    const widen = () => setWide(roomy.matches);
    roomy.addEventListener('change', widen);
    const popped = () => {
      const all = screensNow.current;
      if (all.length <= 1) return;
      if (all[all.length - 1]?.name === 'board') leave();
      setScreens(all.slice(0, -1));
    };
    window.addEventListener('popstate', popped);
    history.replaceState({ depth: 1 }, '');
    load()
      .then(() => {
        ready.current = true;
        applyLanguage(storedLanguage());
        shelf.reload();
        for (const text of takeGpuiAutosaves()) {
          try {
            shelf.keep(text);
          } catch (error) {
            console.error(error);
          }
        }
      })
      .catch((error) => console.error(error));
    // Another tab of the app, or of the GPUI build, changed the files.
    const changed = (event: StorageEvent) => {
      if (ready.current && (event.key === null || event.key.startsWith('cardinal/phone/'))) shelf.reload();
    };
    window.addEventListener('storage', changed);
    const fonts = ['400 16px Geist', '600 16px Geist', '400 16px Inter', '600 16px Inter', '16px "Ancolia Mono"', '16px Excalifont'];
    Promise.all(fonts.map((font) => document.fonts.load(font))).catch((error) => console.error(error));
    return () => {
      scheme.removeEventListener('change', follow);
      roomy.removeEventListener('change', widen);
      window.removeEventListener('popstate', popped);
      window.removeEventListener('storage', changed);
    };
  }, []);

  useEffect(() => {
    if (screen.name === 'home' && reader) {
      reader.free();
      reader = null;
      readerOf = -1;
    }
  }, [screen.name]);

  let body;
  if (screen.name === 'settings') {
    body = (
      <Settings
        page={screen.page}
        mode={mode}
        language={language}
        used={shelf.used}
        files={shelf.files.length}
        onPage={(page) => go({ name: 'settings', page })}
        onBack={back}
        onMode={setMode}
        onLanguage={setLanguage}
      />
    );
  } else if (screen.name === 'document' && shown && readerFor(shown)) {
    const file = shown;
    const presentation = presentationOf(file);
    body = (
      <DocumentReader
        reader={readerFor(file)!}
        paper={screen.paper}
        title={file.title}
        dark={dark}
        onBack={back}
        onPresent={presentation ? () => go({ name: 'present', id: file.id, presentation }) : undefined}
      />
    );
  } else if (screen.name === 'present' && shown && readerFor(shown)) {
    body = <Presenting reader={readerFor(shown)!} presentation={screen.presentation} dark={dark} onClose={back} />;
  } else if (screen.name === 'board' && editor) {
    body = wide ? <Desk
        key={screen.id}
        editor={editor}
        dark={dark}
        onClose={back}
        onBackup={() => shelf.save(screen.id, saveBoard(editor))}
        onOpen={() => input.current?.click()}
        onSettings={() => go({ name: 'settings', page: 'main' })}
      /> : <Board key={screen.id} editor={editor} dark={dark} onClose={back} />;
  } else {
    body = <Home shelf={shelf} dark={dark} onOpen={openFile} onSettings={() => go({ name: 'settings', page: 'main' })} onPick={() => input.current?.click()} />;
  }

  if (wide) {
    return (
      <div className="h-full overflow-hidden bg-background">
        {ready.current && (
          <Shell
            shelf={shelf}
            dark={dark}
            mode={mode}
            family={family}
            accent={accentId(family, accent)}
            language={language}
            wordsVersion={wordsVersion}
            onMode={setMode}
            onAccent={setAccent}
            onFamily={setFamily}
            onLanguage={(code) => {
              setLanguageState(code);
              saveLanguage(code);
              applyLanguage(code);
            }}
          />
        )}
      </div>
    );
  }

  return (
    <>
      <input ref={input} type="file" accept=".cardinal,application/json" hidden onChange={picked} />
      <div key={wordsVersion} className="h-full overflow-hidden bg-background">
        {body}
      </div>
    </>
  );
}
