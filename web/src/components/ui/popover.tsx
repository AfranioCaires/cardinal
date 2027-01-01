import { Popover as PopoverPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';
import { closeFocus, noteOpener } from './focus';

// shadcn's popover as the desktop draws its popovers (theme/tokens.rs `Component::Menu`, `inset::POPOVER`): `raised`,
// a hairline rim, 12 px corners, 4 px padding and the floating shadow, sized by what it holds.

function Popover(props: React.ComponentProps<typeof PopoverPrimitive.Root>) {
  return <PopoverPrimitive.Root data-slot="popover" {...props} />;
}

function PopoverTrigger({ onPointerDown, onKeyDown, ...props }: React.ComponentProps<typeof PopoverPrimitive.Trigger>) {
  return <PopoverPrimitive.Trigger data-slot="popover-trigger" {...props} {...noteOpener({ onPointerDown, onKeyDown })} />;
}

function PopoverContent({ className, align = 'start', sideOffset = 6, onCloseAutoFocus, ...props }: React.ComponentProps<typeof PopoverPrimitive.Content>) {
  return (
    <PopoverPrimitive.Portal>
      <PopoverPrimitive.Content
        data-slot="popover-content"
        align={align}
        sideOffset={sideOffset}
        onCloseAutoFocus={onCloseAutoFocus ?? closeFocus}
        className={cn(
          'z-50 rounded-lg border border-[var(--hairline)] bg-[var(--raised)] p-1 text-[var(--text)] shadow-[var(--float-shadow)] outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:duration-[120ms] motion-reduce:animate-none',
          className,
        )}
        {...props}
      />
    </PopoverPrimitive.Portal>
  );
}

export { Popover, PopoverContent, PopoverTrigger };
