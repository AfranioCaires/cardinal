import type * as React from 'react';
import { cn } from '@/lib/utils';

function Textarea({ className, ...props }: React.ComponentProps<'textarea'>) {
  return (
    <textarea
      data-slot="textarea"
      className={cn(
        'field-sizing-content min-h-11 w-full resize-none rounded-md border border-input bg-background px-3 py-2.5 text-base leading-[22px] text-foreground outline-none placeholder:text-faint',
        className,
      )}
      {...props}
    />
  );
}

export { Textarea };
