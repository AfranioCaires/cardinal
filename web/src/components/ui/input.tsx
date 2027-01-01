import type * as React from 'react';
import { cn } from '@/lib/utils';

function Input({ className, type, ...props }: React.ComponentProps<'input'>) {
  return (
    <input
      type={type}
      data-slot="input"
      className={cn(
        'h-11 w-full min-w-0 rounded-md bg-muted px-3 text-base leading-[22px] text-foreground outline-none placeholder:text-faint focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] disabled:opacity-50',
        className,
      )}
      {...props}
    />
  );
}

export { Input };
