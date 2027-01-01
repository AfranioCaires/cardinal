import type * as React from 'react';
import { Icon } from '@/components/icon';
import { Editor as Core } from '../../core/cardinal_web.js';

// The desktop draws every interface icon through its measured optics (cardinal-editor's optics table), scaled and
// shifted so the set looks even; the desk draws them the same way.

const sources = import.meta.glob<string>('../../../../crates/cardinal/assets/ui-icons/*.svg', { query: '?raw', import: 'default', eager: true });
const keys = new Map(Object.entries(sources).map(([path, svg]) => [svg, `icons/${path.split('/').pop()}`]));
const fits = new Map<string, number[]>();

function fit(key: string, size: number): number[] {
  const name = `${key} ${size}`;
  let known = fits.get(name);
  if (!known) {
    known = Array.from(Core.icon_fit(key, size));
    fits.set(name, known);
  }
  return known;
}

/** An [`Icon`] in a `size` pixel slot, drawn at the size and place the desktop gives it. */
export function FitIcon({ svg, size = 20, style, ...props }: { svg: string; size?: number } & React.ComponentProps<'span'>) {
  const key = keys.get(svg);
  if (!key) return <Icon svg={svg} size={size} style={style} {...props} />;
  const [side, dx, dy] = fit(key, size);
  return (
    <span aria-hidden="true" {...props} style={{ display: 'grid', flex: 'none', placeItems: 'center', width: size, height: size, ...style }}>
      <Icon svg={svg} size={side} style={{ transform: `translate(${dx}px, ${dy}px)` }} />
    </span>
  );
}
