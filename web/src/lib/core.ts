import init, {
  Reader,
  accent_named,
  accent_swatches,
  catalog as catalog_json,
  document_cover,
  document_from,
  embed_in_png,
  example_file,
  shortcut_hint,
  key_action,
  export_diagram,
  export_formats,
  export_image,
  import_file,
  readable_extensions,
  blank_diagram,
  blank_paper,
  blank_presentation,
  fold,
  free_name,
  languages,
  primary_action,
  renamed,
  repository,
  resolve_language,
  set_language,
  set_theme,
  shortcut_list,
  space_name,
  space_renamed,
  sql_dialects,
  strings,
  summary,
  template_added,
  template_cards,
  template_file,
  template_removed,
  theme,
  theme_accent,
  theme_list,
  version,
} from '../core/cardinal_web.js';
import wasmUrl from '../core/cardinal_web_bg.wasm?url';

export type { Reader };

export interface Entry {
  id: string;
  name: string;
  kind: string;
}

export interface Line {
  color: string;
  width: number;
  dash?: [number, number];
}

export interface Piece {
  text: string;
  font: string;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  color: string;
  highlight?: string;
}

export type Shape =
  | { k: 'rect'; x: number; y: number; w: number; h: number; radius: number; fill?: string; stroke?: Line }
  | { k: 'ellipse'; x: number; y: number; w: number; h: number; fill?: string; stroke?: Line }
  | { k: 'path'; points: number[]; closed: boolean; fill?: string; stroke?: Line }
  | { k: 'text'; x: number; y: number; w: number; h: number; size: number; align: 'left' | 'center' | 'right'; pieces: Piece[] }
  | { k: 'bar'; x: number; y: number; w: number; h: number; color: string }
  | { k: 'image'; x: number; y: number; w: number; h: number; frame: [number, number, number, number]; radius: number; src: string }
  | { k: 'clip'; x: number; y: number; w: number; h: number }
  | { k: 'unclip' };

export interface Theme {
  sheet: string;
  ink: string;
  inkMuted: string;
  accent: string;
  hairline: string;
}

let ready: Promise<unknown> | null = null;

/** Loads the wasm core once. */
export function load(): Promise<unknown> {
  ready ??= init({ module_or_path: wasmUrl });
  return ready;
}

/** Sets the language of the core's words and returns them by catalog key. Call after [`load`]. */
export function useLanguage(code: string): Record<string, string> {
  set_language(code);
  return JSON.parse(strings());
}

/** The language the interface takes for the browser's locale. */
export function languageFor(locale: string): string {
  return resolve_language(locale);
}

export interface Language {
  code: string;
  name: string;
}

export function languageList(): Language[] {
  return JSON.parse(languages());
}

/** What the list of files shows of a stored file; `kind` is `paper`, `presentation` or a diagram kind. */
export interface Summary {
  title: string;
  kind: string;
  item: string;
}

export function summarize(text: string): Summary {
  return JSON.parse(summary(text));
}

/** The text of a new file: an empty diagram of `kind`, a blank document (`paper`) or a presentation. */
export function blank(kind: string, name: string): string {
  if (kind === 'paper') return blank_paper(name);
  if (kind === 'presentation') return blank_presentation(name);
  return blank_diagram(kind, name);
}

export { fold, renamed, repository, version };

/** `name`, numbered from 2 until none of `taken` has it. */
export function freeName(name: string, taken: string[]): string {
  return free_name(name, JSON.stringify(taken));
}

export function open(bytes: Uint8Array): Reader {
  return Reader.open(bytes);
}

export function themeOf(dark: boolean): Theme {
  return JSON.parse(theme(dark));
}

export interface SketchStroke {
  points: number[];
  closed: boolean;
  solid: boolean;
  dashed: boolean;
}

/** A kind's small drawing, in a box of `extent` (x, y, width, height). */
export interface Sketch {
  extent: [number, number, number, number];
  strokes: SketchStroke[];
}

export interface CategoryEntry {
  id: string;
  label: string;
  kinds: number;
  examples: number;
}

export interface KindEntry {
  id: string;
  label: string;
  chip: string;
  detail: string;
  category: string;
  sketch: Sketch;
}

export interface ExampleEntry {
  id: string;
  label: string;
  detail: string;
  kind: string;
  chip: string;
  category: string;
}

export interface DocumentEntry {
  id: string;
  label: string;
  detail: string;
  category: string | null;
  blank: boolean;
}

/** The start screen's kinds, examples and document templates, in the active language. */
export interface Catalog {
  categories: CategoryEntry[];
  kinds: KindEntry[];
  examples: ExampleEntry[];
  documents: DocumentEntry[];
}

export function catalog(): Catalog {
  return JSON.parse(catalog_json());
}

/** The `.cardinal` text of a new file holding example `id`. */
export function exampleText(id: string): string {
  return example_file(id);
}

/** The `.cardinal` text of a new file holding a document from template `slug`. */
export function documentText(slug: string): string {
  return document_from(slug);
}

/** Page 1 of the document from template `slug` as SVG, as the desktop draws its start-screen card. */
export function documentCover(slug: string, dark: boolean): string {
  const now = new Date();
  return document_cover(slug, dark, now.getFullYear(), now.getMonth() + 1, now.getDate());
}

/** A document read from a file of any format the core reads. */
export interface Imported {
  text: string;
  /** The tool the file came from, as the desktop's message names it; `null` for Cardinal's own files. */
  label: string | null;
  warnings: string[];
}

export function importFile(name: string, bytes: Uint8Array): Imported[] {
  return JSON.parse(import_file(name, bytes));
}

/** The extensions, without the dot, of every file the core opens. */
export function readableExtensions(): string[] {
  return JSON.parse(readable_extensions());
}

export interface ExportFormat {
  id: string;
  label: string;
  ext: string;
}

/** The formats diagram `model` of the `.cardinal` file `bytes` saves to. */
export function exportFormats(bytes: Uint8Array, model: string): ExportFormat[] {
  return JSON.parse(export_formats(bytes, model));
}

/** Diagram `model` of the `.cardinal` file `bytes` in format `id`; PNG comes as the SVG to draw. */
export function exportFile(bytes: Uint8Array, model: string, id: string): Uint8Array {
  return export_diagram(bytes, model, id);
}

/** What an image export covers and how it looks, as the desktop's export dialog sets it. */
export interface PictureOptions {
  /** The ids of the elements to draw, with what is attached to them; empty draws the whole diagram. */
  only: number[];
  transparent: boolean;
  /** Stores the drawn part in the picture, so Cardinal and draw.io open it as an editable diagram. */
  embed: boolean;
}

/** Diagram `model` of the `.cardinal` file `bytes` as an SVG picture of what `options` selects. */
export function exportImage(bytes: Uint8Array, model: string, options: PictureOptions): string {
  return export_image(bytes, model, JSON.stringify(options.only), options.transparent, options.embed);
}

/** The PNG `png` with the part of diagram `model` of `bytes` that `only` selects stored inside. */
export function embedInPng(png: Uint8Array, bytes: Uint8Array, model: string, only: number[]): Uint8Array {
  return embed_in_png(png, bytes, model, JSON.stringify(only));
}

/** A theme of the settings' select: a family in one mode, with the colours of its swatch. */
export interface ThemeEntry {
  family: string;
  dark: boolean;
  name: string;
  sheet: string;
  edge: string;
  accent: string;
}

/** Every theme family light, then every one dark, as the desktop's select lists them. */
export function themeList(): ThemeEntry[] {
  return JSON.parse(theme_list());
}

/** The accent family `family` keeps when it is chosen with `accent`. */
export function themeAccent(family: string, accent: string): string {
  return theme_accent(family, accent);
}

let themeNow = '';

/** Makes the core draw in theme `family` with `accent`; answers the stylesheet tokens that differ from its own. */
export function setTheme(family: string, accent: string, dark: boolean): [string, string][] {
  themeNow = `${family}:${accent}`;
  return JSON.parse(set_theme(family, accent, dark));
}

/** The theme family and accent the core draws in now, as a key for pictures it drew. */
export function themeKey(): string {
  return themeNow;
}

/** The SQL dialects a new project can start with, as the settings file names them and as shown. */
export function sqlDialects(): { id: string; label: string }[] {
  return JSON.parse(sql_dialects());
}

/** One area of the shortcuts page, with its (action, keys) rows. */
export interface ShortcutArea {
  label: string;
  entries: [string, string][];
}

const hints = new Map<string, string>();

/** The key of action `action` of the shared shortcuts table, as people read it; empty for none. */
export function keysOf(action: string): string {
  let hint = hints.get(action);
  if (hint === undefined) {
    hint = shortcut_hint(action);
    hints.set(action, hint);
  }
  return hint;
}

/** The action of the shared shortcuts table that key press `event` runs in `context` (`Canvas`, `Workspace`), or ''. */
export function actionOf(event: KeyboardEvent, context = 'Canvas'): string {
  return key_action(event.key, event.code ?? '', event.ctrlKey || event.metaKey, event.altKey, event.shiftKey, context);
}

/** The shortcuts page's areas for the search `query`. */
export function shortcutList(query: string): ShortcutArea[] {
  return JSON.parse(shortcut_list(query));
}

/** The main action the title bar offers for a diagram of kind `kind`: `toLogical`, `sql`, or empty for none. */
export function primaryAction(kind: string): string {
  return primary_action(kind);
}

/** The workspace's name in `manifest`, the text of `space.json`; the default name when it has none. */
export function spaceNameOf(manifest: string): string {
  return space_name(manifest);
}

/** `manifest` with the workspace renamed `name`, keeping the rest. */
export function spaceRenamed(manifest: string, name: string): string {
  return space_renamed(manifest, name);
}

/** One of the user's templates, as its card shows it. */
export interface TemplateCard {
  name: string;
  kind: string;
}

/** The user's templates in `list`, the text of `templates.json`. */
export function templateCards(list: string): TemplateCard[] {
  return JSON.parse(template_cards(list));
}

/** `list` with a template of what `only` selects of diagram `model` of `bytes` (all of it when empty), and its name. */
export function templateAdded(list: string, bytes: Uint8Array, model: string, only: number[]): [string, string] {
  return JSON.parse(template_added(list, bytes, model, JSON.stringify(only)));
}

export function templateRemoved(list: string, index: number): string {
  return template_removed(list, index);
}

/** The text of a new `.cardinal` file made from template `index` of `list`. */
export function templateFile(list: string, index: number): string {
  return template_file(list, index);
}

/** An accent the settings offer, as CSS colours for one theme. */
export interface Swatch {
  id: string;
  label: string;
  accent: string;
  hover: string;
  on: string;
  wash: string;
  text: string;
  danger: [string, string] | null;
}

/** The accents theme family `family` offers, for the dark or the light theme. */
export function swatches(family: string, dark: boolean): Swatch[] {
  return JSON.parse(accent_swatches(family, dark));
}

/** The accent id a stored setting stands for in theme family `family`, its first accent for an unknown one. */
export function accentId(family: string, stored: string): string {
  return accent_named(family, stored);
}
