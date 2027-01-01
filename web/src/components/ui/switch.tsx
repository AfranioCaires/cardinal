import { Switch as SwitchPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';

// shadcn's switch in the desktop's look (docs/design-system-v1.md, Toggle): a 26 by 15 track, the accent when on
// and `hairline-strong` when off, an 11 px knob.

function Switch({ className, ...props }: React.ComponentProps<typeof SwitchPrimitive.Root>) {
  return (
    <SwitchPrimitive.Root
      data-slot="switch"
      className={cn(
        'inline-flex h-[15px] w-[26px] flex-none items-center rounded-full bg-[var(--hairline-strong)] p-[2px] transition-colors duration-[120ms] outline-none focus-visible:shadow-[0_0_0_3px_var(--accent-wash)] disabled:opacity-50 data-[state=checked]:bg-[var(--accent)]',
        className,
      )}
      {...props}
    >
      <SwitchPrimitive.Thumb className="block size-[11px] rounded-full bg-[var(--raised)] transition-transform duration-[120ms] data-[state=checked]:translate-x-[11px] data-[state=checked]:bg-[var(--on-accent)]" />
    </SwitchPrimitive.Root>
  );
}

export { Switch };
