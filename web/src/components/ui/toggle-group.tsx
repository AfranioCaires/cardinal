import { ToggleGroup as ToggleGroupPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';

// shadcn's toggle group as the phone's segmented tracks: a recessed track, the chosen segment raised on it.

function ToggleGroup({ className, ...props }: React.ComponentProps<typeof ToggleGroupPrimitive.Root>) {
  return (
    <ToggleGroupPrimitive.Root
      data-slot="toggle-group"
      className={cn('flex h-11 gap-1 rounded-md bg-muted p-1', className)}
      {...props}
    />
  );
}

function ToggleGroupItem({ className, ...props }: React.ComponentProps<typeof ToggleGroupPrimitive.Item>) {
  return (
    <ToggleGroupPrimitive.Item
      data-slot="toggle-group-item"
      className={cn(
        'flex min-w-0 flex-1 items-center justify-center gap-1.5 rounded-sm text-sm leading-[18px] whitespace-nowrap text-muted-foreground transition-colors duration-[120ms] outline-none [-webkit-tap-highlight-color:transparent] touch-manipulation focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] data-[state=on]:bg-[var(--chosen)] data-[state=on]:text-foreground data-[state=on]:shadow-[var(--chosen-shadow)]',
        className,
      )}
      {...props}
    />
  );
}

export { ToggleGroup, ToggleGroupItem };
