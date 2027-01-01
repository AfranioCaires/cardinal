import { Switch as SwitchPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';

// shadcn's switch as the desktop draws its small switch (crates/cardinal/src/ui.rs `switch`, theme.rs): a 28 by 16
// track, ink when on and the 3:1 control edge when off, a 12 px knob in `on-primary`.

function Switch({ className, ...props }: React.ComponentProps<typeof SwitchPrimitive.Root>) {
  return (
    <SwitchPrimitive.Root
      data-slot="switch"
      className={cn(
        'inline-flex h-4 w-7 flex-none items-center rounded-full bg-[color-mix(in_srgb,var(--text-muted)_70%,var(--raised))] p-[2px] transition-colors duration-[120ms] outline-none focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] disabled:opacity-50 data-[state=checked]:bg-[var(--text)]',
        className,
      )}
      {...props}
    >
      <SwitchPrimitive.Thumb className="block size-3 rounded-full bg-[var(--on-primary)] transition-transform duration-[120ms] data-[state=checked]:translate-x-3" />
    </SwitchPrimitive.Root>
  );
}

export { Switch };
