import init, {
  Reader,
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
