import type * as React from 'react';
import { cn } from '@/lib/utils';

function Card({ className, ...props }: React.ComponentProps<'div'>) {
  return (
    <div
      data-slot="card"
      className={cn(
        'relative overflow-hidden rounded-lg bg-card text-card-foreground shadow-[inset_0_0_0_1px_var(--hairline)] [&>*+*]:shadow-[inset_0_1px_0_var(--hairline)]',
        className,
      )}
      {...props}
    />
  );
}

export { Card };
