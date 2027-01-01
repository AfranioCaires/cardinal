import { cva, type VariantProps } from 'class-variance-authority';
import { Slot } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';

// shadcn's button on the phone's measures: 44 px taps, and colours that fade in place on hover and press.
const buttonVariants = cva(
  "inline-flex shrink-0 items-center justify-center gap-2 rounded-md whitespace-nowrap transition-colors duration-[120ms] outline-none select-none [-webkit-tap-highlight-color:transparent] touch-manipulation focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] disabled:pointer-events-none [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-5",
  {
    variants: {
      variant: {
        default:
          'bg-primary text-primary-foreground active:bg-[var(--primary-hover)] [@media(hover:hover)]:hover:bg-[var(--primary-hover)] disabled:opacity-50',
        secondary:
          'bg-secondary text-secondary-foreground shadow-[inset_0_0_0_1px_var(--hairline-strong)] active:bg-recessed [@media(hover:hover)]:hover:bg-recessed disabled:opacity-50',
        destructive: 'bg-destructive text-destructive-foreground disabled:opacity-50',
        ghost: 'text-foreground active:bg-pressed [@media(hover:hover)]:hover:bg-accent disabled:text-faint disabled:opacity-55',
      },
      size: {
        default: 'h-11 px-4 text-[15px] leading-5 font-semibold',
        icon: 'size-11',
      },
    },
    defaultVariants: { variant: 'default', size: 'default' },
  },
);

function Button({
  className,
  variant,
  size,
  asChild = false,
  ...props
}: React.ComponentProps<'button'> & VariantProps<typeof buttonVariants> & { asChild?: boolean }) {
  const Comp = asChild ? Slot.Root : 'button';
  return <Comp data-slot="button" className={cn(buttonVariants({ variant, size, className }))} {...props} />;
}

export { Button, buttonVariants };
