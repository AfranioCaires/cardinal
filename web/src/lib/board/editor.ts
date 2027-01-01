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
  naming?: 'class' | 'label' | 'text' | 'name';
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
  /** The side of the glyph in its 16 px slot and its shift, as the desktop draws it. */
  fit: [number, number, number];
  /** The same in the 15 px slot of a row of the wide rail. */
  rowFit: [number, number, number];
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
  /** The format bar over the selection, when something is selected and nothing is under way. */
  bar: Bar | null;
  minimap: Minimap | null;
  snap: boolean;
  dirty: boolean;
}

/** What every selected element takes from the format bar's style buttons. */
export interface Offer {
  fill: boolean;
  border: boolean;
  looks: boolean;
  line: boolean;
  corners: boolean | null;
  /** The shape whose service the bar offers to pick. */
  service: number | null;
}

/** The look of the text the formatting controls change. */
export interface Look {
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  color: string | null;
  size: number;
  align: number | null;
  wrap: boolean;
  alignable: boolean;
}

/** The selection's box on the canvas and what the format bar offers it. */
export interface Bar {
  x: number;
  y: number;
  w: number;
  h: number;
  offer: Offer;
  look: Look | null;
  fill: string | null;
  border: string | null;
  lineWidth: number | null;
  dashed: boolean;
  arrow: boolean;
}

/** The whole diagram, its shapes and the part in view, in diagram units as x, y, w, h. */
export interface Minimap {
  world: [number, number, number, number];
  shapes: [number, number, number, number][];
  view: [number, number, number, number];
}

/** The colours the format bar and the inspector offer. */
export interface Palettes {
  fills: string[];
  inks: string[];
  textColors: string[];
  highlights: string[];
  looks: [string, string, string][];
  widths: number[];
}

/** What the canvas menu offers for the selection. */
export interface Menu {
  selected: number;
  locked: boolean;
  anyLocked: boolean;
  turns: boolean;
  styleCopied: boolean;
  quick: boolean;
  adds: 'attribute' | 'field' | null;
  hasLink: boolean;
  links: [string, number][];
  groups: boolean;
}

/** The inspector's sections past the phone sheet's. */
export interface Sections {
  look: Look | null;
  linked: { id: number; label: string }[];
  container: boolean | null;
  linkTargets: string[];
  linkChosen: number;
  linkParts: string[];
  linkPart: number;
  colors: { name: string; label: string; value: string | null; shown: string }[];
  fields: Fields | null;
  /** The service of the one selected shape, when it can stand for one. */
  service: { name: string; bound: boolean; card: boolean } | null;
}

/** The field list of the one selected table, and its picked field. */
export interface Fields {
  rows: { tag: string; name: string; dataType: string; depth: number; key: boolean }[];
  picked: number | null;
  documents: boolean;
  name: string;
  dataType: string;
  complement: string;
  dictionary: string;
  key: boolean;
  unique: boolean;
}

/** The diagram's own properties, when nothing is selected. */
export interface DiagramProps {
  title: string;
  name: string;
  author: string;
  notations: string[];
  notation: number;
  sketch: boolean | null;
  treeDown: boolean | null;
  mindRight: boolean | null;
  manual: boolean | null;
  yourdon: boolean | null;
  sql: [string, string] | null;
  notes: string;
  content: [string, number][];
}

export interface LayerRow {
  id: number;
  name: string;
  hidden: boolean;
  locked: boolean;
  count: number;
  active: boolean;
}

export interface Note {
  id: number;
  author: string;
  when: string;
  text: string;
}

export interface Comments {
  scope: string;
  target: string;
  resolved: number;
  empty: string | null;
  threads: (Note & { resolved: boolean; on: string | null; replies: Note[] })[];
}

export interface CheckPanel {
  relational: boolean;
  summary: string | null;
  groups: { severity: 'error' | 'warning' | 'hint'; title: string; findings: { index: number; message: string; why: string; fix: string | null; types: boolean }[] }[];
  rules: { id: string; title: string; on: boolean }[];
  types: string[];
}

/** The normalization workbench's analysis of a typed schema. */
export interface FdPanel {
  error: string | null;
  form: string;
  keys: string;
  problems: [string, string, string][];
  relations: [string, string][];
  apply: string | null;
}

export interface SqlPanel {
  targets: [string, string][];
  target: string;
  ext: string;
  text: string;
  problems: { message: string; severity: 'error' | 'warning' | 'info'; fixes: [string, string][] }[];
  heading: string | null;
  errors: boolean;
  fixable: boolean;
  version: string | null;
  migration: boolean;
  prisma: { version: string; provider: number; providers: string[] } | null;
}

export interface TextPanel {
  languages: string[];
  language: string;
  text: string;
  writable: boolean;
  hint: string | null;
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
