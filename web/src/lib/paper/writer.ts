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
}

/** The toolbar's menus: the style names, the text colours and highlights (name and CSS colour), the Insert groups. */
export interface Choices {
  styles: string[];
  colors: [string, string | null][];
  highlights: [string, string | null][];
  insert: Item[][];
}

export interface Diagram {
  id: string;
  name: string;
  kind: string;
}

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
  };
  const known = named[event.key];
  if (known) return known;
  if (!(event.ctrlKey || event.metaKey)) return null;
  // Shift and Alt change what a digit types (Shift+7 is "&" on a US keyboard); the keymap names the key itself.
  if (event.code.startsWith('Digit')) return event.code.slice(5);
  if (event.code.startsWith('Key')) return event.code.slice(3).toLowerCase();
  return event.key.length === 1 ? event.key.toLowerCase() : null;
}
