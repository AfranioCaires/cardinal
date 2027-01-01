import type * as React from 'react';
import styles from './FileSign.module.css';

/** The sign of a file that is written rather than drawn: a slide for a presentation `width` wide, or a page. */
export function FileSign({ kind, width = 48 }: { kind: string; width?: number }) {
  const unit = width / 48;
  if (kind === 'presentation') {
    return (
      <span
        className={styles.slide}
        style={{ width, height: 30 * unit, '--unit': `${unit}px` } as React.CSSProperties}
        aria-hidden="true"
      >
        <span className={styles.frame} />
        <span className={styles.title} />
        <span className={styles.line} />
        <span className={styles.picture} />
      </span>
    );
  }
  return (
    <span className={styles.page} aria-hidden="true">
      <span className={styles.heading} />
      <span style={{ top: 14, width: 20 }} />
      <span style={{ top: 19, width: 20 }} />
      <span style={{ top: 24, width: 16 }} />
      <span style={{ top: 29, width: 20 }} />
    </span>
  );
}
