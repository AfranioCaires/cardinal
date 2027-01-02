import { Writer } from '../../core/cardinal_web.js';

export { Writer };

/** A box on a page, in points. */
export interface Boxed {
  page: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Item {
  label: string;
  icon: string;
  group: number;
}

/** What the core says the editor draws over the pages and in its toolbar (writer.rs `State`). */
export interface WriterState {
  caret: Boxed | null;
  ink: string | null;
  selection: Boxed[];
  block: Boxed | null;
  diagram: boolean;
  style: string;
  styleIndex: number | null;
  writable: boolean;
  marking: boolean;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  color: string | null;
  align: number | null;
  list: 'bullets' | 'numbers' | null;
  slash: { items: Item[]; index: number } | null;
  words: number;
  selectedWords: number;
  dirty: boolean;
  back: boolean;
}

/** The toolbar's menus: the style names, the text colours and highlights (name and CSS colour), the Insert groups. */
export interface Choices {
  styles: string[];
  colors: [string, string | null][];
  highlights: [string, string | null][];
  insert: Item[][];
}

/** A diagram of the project as the Insert menu lists it (writer.rs `PickerDiagram`). */
export interface Diagram {
  id: string;
  name: string;
  chip: string;
  used: string | null;
}

/** A cover text typed over where the page draws it, in points of its page (writer/panel.rs `CoverText`). */
export interface CoverText {
  key: string;
  page: number;
  x: number;
  y: number;
  w: number;
  h: number;
  size: number;
  from: number;
  to: number;
  label: string;
  strong: boolean;
}

export type GhostPiece =
  | { shape: 'text'; x: number; y: number; w: number; h: number; size: number; text: string; family: string; weight: number; tracking: number; value: boolean }
  | { shape: 'frame'; x: number; y: number; w: number; h: number; color: string; width: number; radius: number };

/** The place an empty cover text keeps (writer/panel.rs `Ghost`). */
export interface Ghost {
  key: string;
  page: number;
  x: number;
  y: number;
  w: number;
  h: number;
  place: CoverText;
  pieces: GhostPiece[];
  rest: string;
  over: string;
  label: string;
}

export interface Covers {
  texts: CoverText[];
  ghosts: Ghost[];
  right: number[];
  statuses: string[];
  status: number;
}

export interface Choice {
  value: string;
  label: string;
}

export interface Source {
  chip: string | null;
  name: string;
}

/** The Properties panel (writer/panel.rs `Props`). */
export type Props =
  | {
      kind: 'document';
      name: string;
      templates: Choice[];
      template: string;
      cover: number;
      logo: string | null;
      aesthetics: Choice[];
      aesthetic: string;
      code: string;
      version: string;
      date: string;
      today: string;
      highlight: string;
      statuses: string[];
      status: number;
      diagrams: number;
      tables: number;
      images: number;
      pages: number;
    }
  | {
      kind: 'diagram';
      model: string;
      heading: string;
      source: Source;
      area: [number, number, number, number] | null;
      found: boolean;
      models: Choice[];
      width: number;
      align: number | null;
      legend: string;
    }
  | {
      kind: 'live';
      model: string;
      title: string;
      source: Source | null;
      models: Choice[];
      dialects: [string[], number] | null;
      found: boolean;
      ddl: boolean;
    };

export interface Said {
  id: number;
  author: string;
  when: string;
  text: string;
  resolved: boolean;
}

export interface Thread extends Said {
  block: number | null;
  anchor: [string, string] | null;
  active: boolean;
  replies: Said[];
}

export interface CommentsPanel {
  threads: Thread[];
  resolved: number;
  target: string | null;
}

export type Followed = { to: 'block' } | { to: 'document'; id: string } | { to: 'broken'; label: string; target: string };

export function stateOf(writer: Writer): WriterState {
  return JSON.parse(writer.state());
}

export function choicesOf(writer: Writer): Choices {
  return JSON.parse(writer.choices());
}

/** Opens paper `paper` of the `.cardinal` file `bytes` for writing, dated today. */
export function openWriter(bytes: Uint8Array, paper: string): Writer {
  const date = new Date();
  return Writer.open(bytes, paper, date.getFullYear(), date.getMonth() + 1, date.getDate());
}

/** The name the keymap gives the key of `event` (`left`, `enter`, `b`, `7`…), or `null` for one the editor leaves. */
export function keyName(event: KeyboardEvent): string | null {
  const named: Record<string, string> = {
    ArrowLeft: 'left',
    ArrowRight: 'right',
    ArrowUp: 'up',
    ArrowDown: 'down',
    Home: 'home',
    End: 'end',
    Enter: 'enter',
    Backspace: 'backspace',
    Delete: 'delete',
    Tab: 'tab',
    Escape: 'escape',
    PageUp: 'pageup',
    PageDown: 'pagedown',
  };
  const known = named[event.key];
  if (known) return known;
  if (!(event.ctrlKey || event.metaKey)) return null;
  // Shift and Alt change what a digit types (Shift+7 is "&" on a US keyboard); the keymap names the key itself.
  if (event.code.startsWith('Digit')) return event.code.slice(5);
  if (event.code.startsWith('Key')) return event.code.slice(3).toLowerCase();
  return event.key.length === 1 ? event.key.toLowerCase() : null;
}
