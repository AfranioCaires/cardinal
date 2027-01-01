import { Editor } from '../../core/cardinal_web.js';
import { load, type Shape } from '../core';

export type { Editor };

export interface Ring {
  x: number;
  y: number;
  w: number;
  h: number;
  turn: number;
}

export interface Row {
  y: number;
  w: number;
  editText: boolean;
  link: boolean;
  duplicate: boolean;
}

/** What the core draws over the diagram, in canvas pixels. */
export interface Overlay {
  rings: Ring[];
  lines: number[][];
  heads: { points: number[]; closed: boolean }[];
  grips: [number, number][];
  newLine: { from: [number, number]; to: [number, number]; ring: Ring | null } | null;
  row: Row | null;
  field: [number, number, number, number] | null;
  title: string;
  canUndo: boolean;
  canRedo: boolean;
  linkTool: boolean;
  linking: boolean;
  gathering: boolean;
  writing: boolean;
  refused: string | null;
  zoom: number;
}

export interface Offered {
  index: number;
  label: string;
  marks: { points: number[]; closed: boolean; fill: boolean }[];
}

export interface Swatch {
  value: string;
  color: string | null;
  name: string;
}

export interface Properties {
  kind: string | null;
  count: number;
  text: string | null;
  fills: Swatch[] | null;
  fill: string | null;
  dash: number | null;
  heads: number | null | undefined;
  course: number | null | undefined;
  size: number | null;
  borders: Swatch[];
  border: string;
  widths: string[];
  width: number | null;
  align: number | null;
  measures: [string, string, string, string] | null;
  heading: string | null;
  rotation: number | null;
  link: string | null;
  notes: string | null;
  dictionary: string | null;
  textColor: string | null;
}

export interface Held {
  title: string;
  kind: string | null;
  locked: boolean;
  editText: boolean;
  link: boolean;
  duplicate: boolean;
  lock: boolean;
}

export interface Field {
  x: number;
  y: number;
  w: number;
  h: number;
  size: number;
  align: 'left' | 'center' | 'right';
  text: string;
  kind: string;
  fresh: boolean;
}

/** A button of the desktop's tool rail. */
export interface RailTool {
  id: string;
  label: string;
  key: string;
  /** 0 navigate, 1 elements, 2 connect: the rail puts a rule between groups. */
  group: number;
  marks: Offered['marks'];
  cue: string | null;
}

export interface Said {
  text: string;
  tone: 'info' | 'ok' | 'error';
}

/** What the desktop canvas draws over the diagram, and the bars around it. */
export interface DeskOverlay {
  shapes: Shape[];
  cursor: string;
  tool: string;
  title: string;
  diagram: string;
  empty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  selected: number;
  writing: boolean;
  status: { kind: string; selected: string | null; count: string; zoom: number; said: Said | null };
}

/** Opens the bytes of a `.cardinal` file for editing on model `model`, or on its first model when it is empty. */
export async function openBoard(bytes: Uint8Array, model = ''): Promise<Editor> {
  await load();
  return Editor.open(bytes, model);
}

/** The document being edited, as `.cardinal` bytes. */
export function saveBoard(editor: Editor): Uint8Array {
  return editor.save();
}
