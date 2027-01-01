import type * as React from 'react';

/**
 * One of the app's SVG icons, given as its source text from the desktop's asset sets, drawn `size` pixels square in
 * `currentColor`.
 */
export function Icon({ svg, size = 20, style, ...props }: { svg: string; size?: number } & React.ComponentProps<'span'>) {
  // The class on the drawing keeps the button's own icon size from overriding the one asked for here.
  const html = svg.replace('<svg', '<svg class="size-full block"');
  return (
    <span
      aria-hidden="true"
      {...props}
      style={{ display: 'grid', flex: 'none', width: size, height: size, ...style }}
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}
