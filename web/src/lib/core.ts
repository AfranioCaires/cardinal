import init, { Reader, set_language, theme } from '../core/cardinal_web.js';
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
  ready ??= init({ module_or_path: wasmUrl }).then(() => set_language('pt-BR'));
  return ready;
}

export function open(bytes: Uint8Array): Reader {
  return Reader.open(bytes);
}

export function themeOf(dark: boolean): Theme {
  return JSON.parse(theme(dark));
}
