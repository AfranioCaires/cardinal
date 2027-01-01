import { cva, type VariantProps } from 'class-variance-authority';
import type * as React from 'react';
import { cn } from '@/lib/utils';

// shadcn's alert as the phone's notices: a wash of the tone, no border and no stripe.
const alertVariants = cva('flex gap-3 rounded-lg p-3 text-foreground', {
  variants: {
    variant: {
      destructive: 'bg-danger-wash',
      warning: 'bg-warning-wash [&>[data-slot=alert-icon]]:text-warning',
    },
  },
  defaultVariants: { variant: 'destructive' },
});

function Alert({ className, variant, ...props }: React.ComponentProps<'div'> & VariantProps<typeof alertVariants>) {
  return <div data-slot="alert" role="alert" className={cn(alertVariants({ variant }), className)} {...props} />;
}

function AlertTitle({ className, ...props }: React.ComponentProps<'strong'>) {
  return <strong data-slot="alert-title" className={cn('text-[15px] leading-5 font-semibold', className)} {...props} />;
}

function AlertDescription({ className, ...props }: React.ComponentProps<'span'>) {
  return <span data-slot="alert-description" className={cn('text-[13px] leading-[18px] text-muted-foreground', className)} {...props} />;
}

export { Alert, AlertDescription, AlertTitle };
