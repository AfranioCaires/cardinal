<script lang="ts">
  import { onMount } from 'svelte';
  import { languageFor, load, open, useLanguage, type Reader } from './lib/core';
  import { Shelf, type File } from './lib/files/shelf.svelte';
  import { saveLanguage, saveMode, storedLanguage, storedMode, type Mode } from './lib/files/store';
  import Home from './lib/home/Home.svelte';
  import './lib/home/phone.css';
  import { setWords, tr } from './lib/i18n';
  import DocumentReader from './lib/reader/DocumentReader.svelte';
  import Presenting from './lib/reader/Presenting.svelte';
  import Settings from './lib/settings/Settings.svelte';
  import Board from './lib/board/Board.svelte';
  import { openBoard, saveBoard, type Editor } from './lib/board/board';

  type Page = 'main' | 'language' | 'credits';
  type Screen =
    | { name: 'home' }
    | { name: 'settings'; page: Page }
    | { name: 'board'; id: number }
    | { name: 'document'; id: number; paper: string }
    | { name: 'present'; id: number; presentation: string };

  const scheme = matchMedia('(prefers-color-scheme: dark)');
  const shelf = new Shelf();

  let mode: Mode = $state(storedMode());
  let systemDark = $state(scheme.matches);
  let language: string | null = $state(storedLanguage());
  /** Counts the times the words changed, so the screens are drawn again in the new language. */
  let wordsVersion = $state(0);
  let ready = $state(false);
  /** The screens walked through, the one shown last; the browser's back button steps back through them. */
  let screens: Screen[] = $state([{ name: 'home' }]);
  let reader: Reader | null = null;
  let readerOf = -1;
  let input: HTMLInputElement;
  /** The diagram open on the board, with the file it came from. */
  let editor: Editor | null = $state(null);
  let editing = -1;

  const dark = $derived(mode === 'dark' || (mode === 'system' && systemDark));
  const screen = $derived(screens[screens.length - 1] ?? { name: 'home' });
  const shown: File | undefined = $derived('id' in screen ? shelf.find(screen.id) : undefined);

  $effect(() => {
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  });

  function applyLanguage() {
    const code = language ?? languageFor(navigator.language);
    setWords(useLanguage(code));
    document.documentElement.lang = code;
    wordsVersion++;
  }

  /** The reader of file `file`, opened again only when another file is shown. */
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

  function go(next: Screen) {
    screens = [...screens, next];
    history.pushState({ depth: screens.length }, '');
  }

  /** Goes back to the screen before, through the browser's history so its back button stays in step. */
  function back() {
    if (screens.length > 1) history.back();
  }

  function stepBack() {
    if (screens.length <= 1) return;
    if (screen.name === 'board') leave();
    screens = screens.slice(0, -1);
  }

  /** Opens file `id` on the screen its kind has: a document to read, slides to show, or a diagram. */
  function openFile(id: number) {
    const file = shelf.find(id);
    if (!file) return;
    if (file.kind === 'paper') go({ name: 'document', id, paper: file.item });
    else if (file.kind === 'presentation') go({ name: 'present', id, presentation: file.item });
    else openDiagram(id, file.item);
  }

  /** Opens diagram `model` of file `id` on the board. */
  async function openDiagram(id: number, model: string) {
    const file = shelf.find(id);
    if (!file) return;
    try {
      const opened = await openBoard(new TextEncoder().encode(file.text), model);
      editor?.free();
      editor = opened;
      editing = id;
      go({ name: 'board', id });
    } catch (error) {
      console.error(error);
      shelf.failure = { title: tr('phone.open_failed_name', { name: file.title }), detail: tr('phone.open_unreadable') };
    }
  }

  /** Closes the board, keeping what it changed in its file. */
  function leave() {
    if (!editor) return;
    if (editor.dirty()) shelf.save(editing, saveBoard(editor));
    editor.free();
    editor = null;
    editing = -1;
  }

  function presentationOf(file: File): string | null {
    const opened = readerFor(file);
    if (!opened) return null;
    const presentations: { id: string }[] = JSON.parse(opened.presentations());
    return presentations[0]?.id ?? null;
  }

  async function picked(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const picked = target.files?.[0];
    target.value = '';
    if (!picked) return;
    const id = shelf.adopt(picked.name, new Uint8Array(await picked.arrayBuffer()));
    if (id !== null) openFile(id);
  }

  function setMode(next: Mode) {
    mode = next;
    saveMode(next);
  }

  function setLanguage(code: string | null) {
    language = code;
    saveLanguage(code);
    applyLanguage();
    back();
  }

  onMount(() => {
    const follow = () => (systemDark = scheme.matches);
    scheme.addEventListener('change', follow);
    const popped = () => stepBack();
    window.addEventListener('popstate', popped);
    history.replaceState({ depth: 1 }, '');
    load()
      .then(() => {
        applyLanguage();
        shelf.reload();
        ready = true;
      })
      .catch((error) => console.error(error));
    // Another tab of the app, or of the GPUI build, changed the files.
    const changed = (event: StorageEvent) => {
      if (ready && (event.key === null || event.key.startsWith('cardinal/phone/'))) shelf.reload();
    };
    window.addEventListener('storage', changed);
    const fonts = ['400 16px Geist', '600 16px Geist', '400 16px Inter', '600 16px Inter', '16px "Ancolia Mono"', '16px Excalifont'];
    Promise.all(fonts.map((font) => document.fonts.load(font))).catch((error) => console.error(error));
    return () => {
      scheme.removeEventListener('change', follow);
      window.removeEventListener('popstate', popped);
      window.removeEventListener('storage', changed);
    };
  });

  $effect(() => {
    if (screen.name === 'home' && reader) {
      reader.free();
      reader = null;
      readerOf = -1;
    }
  });
</script>

<input bind:this={input} type="file" accept=".cardinal,application/json" hidden onchange={picked} />

<div class="app phone">
  {#key wordsVersion}
    {#if screen.name === 'settings'}
      <Settings
        page={screen.page}
        {mode}
        {language}
        used={shelf.used}
        files={shelf.files.length}
        onpage={(page) => go({ name: 'settings', page })}
        onback={back}
        onmode={setMode}
        onlanguage={setLanguage}
      />
    {:else if screen.name === 'document' && shown && readerFor(shown)}
      {const file = $derived(shown)}
      <DocumentReader
        reader={readerFor(file)!}
        paper={screen.paper}
        title={file.title}
        {dark}
        onback={back}
        onpresent={presentationOf(file)
          ? () => {
              const presentation = presentationOf(file);
              if (presentation) go({ name: 'present', id: file.id, presentation });
            }
          : undefined}
      />
    {:else if screen.name === 'present' && shown && readerFor(shown)}
      <Presenting reader={readerFor(shown)!} presentation={screen.presentation} {dark} onclose={back} />
    {:else if screen.name === 'board' && editor}
      <Board {editor} {dark} onclose={back} />
    {:else}
      <Home {shelf} {dark} onopen={openFile} onsettings={() => go({ name: 'settings', page: 'main' })} onpick={() => input.click()} />
    {/if}
  {/key}
</div>

<style>
  .app {
    height: 100%;
    overflow: hidden;
    background: var(--chrome);
  }
</style>
