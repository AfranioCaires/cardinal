// The files and settings the app keeps in this browser, in the same `localStorage` entries and format as the GPUI web
// build (crates/cardinal/src/store.rs and phone/files.rs), so the files people saved there show up here and the other
// way round:
//
// - `cardinal/phone/<id>.cardinal`: each file, as `.cardinal` text;
// - `cardinal/phone/order.json`: `[{"id", "edited"}]`, the last changed first, `edited` in Unix seconds or 0;
// - `cardinal/settings.json`: the preferences, of which this app reads and writes `mode` and `language`.

const PREFIX = 'cardinal/';
const FOLDER = 'phone';
const ORDER = `${FOLDER}/order.json`;
const SETTINGS = 'settings.json';
const EXTENSION = 'cardinal';

/** What `localStorage` holds for one site in Chrome, Firefox and Safari, in characters of names and text. */
export const BROWSER_ROOM = 5 * 1024 * 1024;

interface Place {
  id: number;
  edited: number;
}

/** A stored file, as read. */
export interface Stored {
  id: number;
  text: string;
  /** When it last changed, in Unix seconds, or 0 when that is not known. */
  edited: number;
}

function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch (error) {
    console.error(error);
    return null;
  }
}

function read(name: string): string | null {
  return storage()?.getItem(PREFIX + name) ?? null;
}

/** Stores `text` under `name`; throws when the browser refuses, as when its storage is full. */
function write(name: string, text: string) {
  const store = storage();
  if (!store) throw new Error('no localStorage');
  store.setItem(PREFIX + name, text);
}

function fileName(id: number): string {
  return `${FOLDER}/${id}.${EXTENSION}`;
}

/** The ids of every stored file, readable or not. */
function storedIds(): number[] {
  const store = storage();
  if (!store) return [];
  const ids: number[] = [];
  const start = `${PREFIX}${FOLDER}/`;
  for (let i = 0; i < store.length; i++) {
    const key = store.key(i);
    if (!key?.startsWith(start)) continue;
    const rest = key.slice(start.length);
    const dot = rest.lastIndexOf('.');
    if (dot < 0 || rest.slice(dot + 1) !== EXTENSION) continue;
    const id = Number(rest.slice(0, dot));
    if (Number.isSafeInteger(id) && id >= 0 && String(id) === rest.slice(0, dot)) ids.push(id);
  }
  return ids;
}

/** The stored files' places, the last changed first; files the order does not name come after, the newest first. */
function order(): Place[] {
  let places: Place[] = [];
  try {
    const parsed: unknown = JSON.parse(read(ORDER) ?? '[]');
    if (Array.isArray(parsed)) {
      places = parsed.filter(
        (place): place is Place => typeof place?.id === 'number' && typeof place?.edited === 'number',
      );
    }
  } catch (error) {
    // An order that does not parse counts as none, as in the GPUI app: the files that are there still show.
    console.error(error);
  }
  const rest = storedIds()
    .filter((id) => !places.some((place) => place.id === id))
    .sort((a, b) => b - a);
  return [...places, ...rest.map((id) => ({ id, edited: 0 }))];
}

function writeOrder(places: Place[]) {
  write(ORDER, JSON.stringify(places));
}

function now(): number {
  return Math.floor(Date.now() / 1000);
}

/** Every stored file, the last changed first, and the room they take in the characters the browser counts. */
export function loadFiles(): { files: Stored[]; used: number } {
  const files: Stored[] = [];
  let used = 0;
  for (const { id, edited } of order()) {
    const name = fileName(id);
    const text = read(name);
    if (text === null) continue;
    used += name.length + text.length;
    files.push({ id, text, edited });
  }
  return { files, used };
}

/** The largest id a stored file has, so a new file never takes the name of one, even one that cannot be read. */
export function largestId(): number {
  return Math.max(0, ...storedIds());
}

let persistAsked = false;

/** Asks the browser not to clear the files when space runs low; asked once per page, as the GPUI app does. */
function keepStorage() {
  if (persistAsked) return;
  persistAsked = true;
  navigator.storage?.persist?.().catch((error) => console.error(error));
}

/** Stores file `id` and puts it first, unless it is stored as it is: looking at a file does not change it. */
export function saveFile(id: number, text: string) {
  const name = fileName(id);
  if (read(name) === text) return;
  write(name, text);
  const places = order().filter((place) => place.id !== id);
  places.unshift({ id, edited: now() });
  writeOrder(places);
  keepStorage();
}

/** Removes file `id` and its place in the order. */
export function removeFile(id: number) {
  storage()?.removeItem(PREFIX + fileName(id));
  writeOrder(order().filter((place) => place.id !== id));
}

/** The stored preferences; missing or unreadable ones read as none. */
function settings(): Record<string, unknown> {
  try {
    const parsed: unknown = JSON.parse(read(SETTINGS) ?? '{}');
    return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? (parsed as Record<string, unknown>) : {};
  } catch (error) {
    console.error(error);
    return {};
  }
}

export type Mode = 'system' | 'light' | 'dark';

/** The colour mode chosen, read as the GPUI app reads it: `mode`, else the older `dark` flag, else the system's. */
export function storedMode(): Mode {
  const stored = settings();
  const mode = { claro: 'light', escuro: 'dark', sistema: 'system' }[String(stored.mode)] ?? stored.mode;
  if (mode === 'light' || mode === 'dark' || mode === 'system') return mode;
  if (stored.dark === true) return 'dark';
  if (stored.dark === false) return 'light';
  return 'system';
}

/** The interface language chosen, or `null` to follow the system's. */
export function storedLanguage(): string | null {
  const language = settings().language;
  return typeof language === 'string' ? language : null;
}

/** Changes the preferences in `change`, keeping every other one the GPUI app stores there. */
function saveSettings(change: (settings: Record<string, unknown>) => void) {
  const next = settings();
  change(next);
  try {
    write(SETTINGS, JSON.stringify(next));
  } catch (error) {
    // Preferences that fail to save are not worth interrupting for, as in the GPUI app: they hold until the page closes.
    console.error(error);
  }
}

/** The accent chosen, as stored; an empty string when none is. */
export function storedAccent(): string {
  const accent = settings().accent;
  return typeof accent === 'string' ? accent : '';
}

export function saveAccent(accent: string) {
  saveSettings((settings) => {
    settings.accent = accent;
  });
}

export function saveMode(mode: Mode) {
  saveSettings((settings) => {
    settings.mode = mode;
    delete settings.theme;
    delete settings.dark;
  });
}

export function saveLanguage(language: string | null) {
  saveSettings((settings) => {
    if (language) settings.language = language;
    else delete settings.language;
  });
}
