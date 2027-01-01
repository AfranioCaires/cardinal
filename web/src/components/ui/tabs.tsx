import { Tabs as TabsPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';

// shadcn's tabs as the title bar's document chips: the open one raised on the bar.

function Tabs(props: React.ComponentProps<typeof TabsPrimitive.Root>) {
  return <TabsPrimitive.Root data-slot="tabs" {...props} />;
}

function TabsList({ className, ...props }: React.ComponentProps<typeof TabsPrimitive.List>) {
  return <TabsPrimitive.List data-slot="tabs-list" className={cn('flex min-w-0 items-center gap-1', className)} {...props} />;
}

function TabsTrigger({ className, ...props }: React.ComponentProps<typeof TabsPrimitive.Trigger>) {
  return (
    <TabsPrimitive.Trigger
      data-slot="tabs-trigger"
      className={cn(
        'flex h-[26px] min-w-0 items-center gap-2 rounded-md px-2 text-[13px] leading-5 text-muted-foreground outline-none transition-colors duration-[120ms] hover:bg-accent focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] data-[state=active]:bg-recessed data-[state=active]:text-foreground',
        className,
      )}
      {...props}
    />
  );
}

export { Tabs, TabsList, TabsTrigger };
