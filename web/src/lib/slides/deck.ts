import { Deck } from '../../core/cardinal_web.js';

export { Deck };

/** A region of the slide shown, in pixels of the slide at 96 to the inch (deck.rs `Region`). */
export interface Region {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A text column of the slide shown (deck.rs `Column`). */
export interface Column {
  region: 'body' | 'aside';
  bounds: Region;
  text: string;
}

export interface Choice {
  value: string;
  label: string;
}

/** What the slide view draws beside and over the slides (deck.rs `DeckState`). */
export interface DeckState {
  selected: number;
  slides: number;
  layouts: string[];
  layout: number;
  title: string;
  title_bounds: [Region, boolean] | null;
  columns: Column[];
  notes: string;
  duration: string;
  transitions: string[];
  transition: number;
  diagrams: [Choice[], string] | null;
  /** How the slide crops and reveals the diagram it links (deck.rs `Linked`). */
  linked: { crop: number; found: boolean; steps: string[]; step: number | null; tour: string | null } | null;
  size: [number, number];
  dirty: boolean;
}

export function deckState(deck: Deck): DeckState | null {
  return JSON.parse(deck.state());
}

/** Opens presentation `presentation` of the `.cardinal` file `bytes` for editing, dated today. */
export function openDeck(bytes: Uint8Array, presentation: string): Deck {
  const date = new Date();
  return Deck.open(bytes, presentation, date.getFullYear(), date.getMonth() + 1, date.getDate());
}
