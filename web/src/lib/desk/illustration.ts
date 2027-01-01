import noResult from '../../../../crates/cardinal/assets/empty/no-result.svg?raw';

// The isometric drawings of the desktop's empty states (crates/cardinal/src/shell/start/parts.rs), repainted with
// the theme's colours as the desktop repaints them: in the light the accent only; in the dark a dark object lit from
// above, its faces the panel lifted toward the text and its lines the faint text colour.

export const DRAWINGS = { noResult };

type Rgb = [number, number, number];

function parse(color: string): Rgb | null {
  const hex = color.trim().match(/^#([0-9a-f]{6})$/i)?.[1];
  if (hex) return [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
  const rgb = color.match(/rgba?\(\s*([\d.]+)[ ,]+([\d.]+)[ ,]+([\d.]+)/);
  return rgb ? [Number(rgb[1]), Number(rgb[2]), Number(rgb[3])] : null;
}

const hex = ([r, g, b]: Rgb) => `#${[r, g, b].map((v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, '0').toUpperCase()).join('')}`;

/** `svg` in the colours of the theme the page shows, as a data URL for an `<img>`. */
export function drawn(svg: string, dark: boolean): string {
  const style = getComputedStyle(document.documentElement);
  const token = (name: string) => parse(style.getPropertyValue(name)) ?? [0, 0, 0];
  const panel = token('--panel');
  const text = token('--text');
  const lift = (amount: number) => hex(panel.map((from, i) => from + ((text[i] ?? 0) - from) * amount) as Rgb);
  const accent = hex(token('--accent'));
  const pairs: [string, string][] = dark
    ? [
        ['#0A0A0A', hex(token('--text-faint'))],
        ['#FFFFFF', lift(0.06)],
        ['fill="#fff"', `fill="${lift(0.06)}"`],
        ['#F6F6F6', lift(0.03)],
        ['#ECECEC', lift(0.005)],
        ['#F4F4F4', lift(0.1)],
        ['#EAEAEA', lift(0.03)],
        ['#DEDEDE', lift(0.005)],
        ['#E6E6E6', lift(0.07)],
        ['#D0D0D0', lift(0.25)],
        ['#C8C8C8', lift(0.25)],
        ['#A1A1A1', lift(0.25)],
        ['#B5B5B5', lift(0.3)],
        ['#8F8F8F', lift(0.3)],
        ['#666', hex(token('--text-muted'))],
        ['#6E64E6', accent],
        ['#3A2FB4', accent],
        ['#4D41D2', accent],
      ]
    : [
        ['#6E64E6', accent],
        ['#3A2FB4', hex(token('--accent-hover'))],
        ['#4D41D2', accent],
        ['#666', hex(token('--text-muted'))],
      ];
  const painted = pairs.reduce((out, [from, to]) => out.replaceAll(from, to), svg);
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(painted)}`;
}
