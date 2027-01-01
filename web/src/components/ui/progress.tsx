import { Progress as ProgressPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';

function Progress({ className, value, indicator, ...props }: React.ComponentProps<typeof ProgressPrimitive.Root> & { indicator?: string }) {
  return (
    <ProgressPrimitive.Root
      data-slot="progress"
      className={cn('relative block h-1 w-full overflow-hidden rounded-[2px] bg-input', className)}
      value={value}
      {...props}
    >
      <ProgressPrimitive.Indicator
        data-slot="progress-indicator"
        className={cn('block h-full bg-foreground', indicator)}
        style={{ width: `${Math.min(Math.max(value ?? 0, 0), 100)}%` }}
      />
    </ProgressPrimitive.Root>
  );
}

export { Progress };
