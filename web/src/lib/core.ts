import init, {
  Reader,
  accent_named,
  accent_swatches,
  catalog as catalog_json,
  document_cover,
  document_from,
  example_file,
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
  renamed,
  repository,
  resolve_language,
  set_language,
  strings,
  summary,
  theme,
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

/** Diagram `model` of the `.cardinal` file `bytes` as an SVG picture, on white or see-through. */
export function exportImage(bytes: Uint8Array, model: string, transparent: boolean): string {
  return export_image(bytes, model, transparent);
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

export function swatches(dark: boolean): Swatch[] {
  return JSON.parse(accent_swatches(dark));
}

/** The accent id a stored setting stands for, the first accent for an unknown one. */
export function accentId(stored: string): string {
  return accent_named(stored);
}
