import { ScrollArea as ScrollAreaPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';

// shadcn's scroll area with the desktop's scrollbar (gpui-component's theme, patched): an overlay that takes no
// width, shown while scrolling and gone 2 s after, a 6 px thumb 4 px from the edge in the strong hairline.

function ScrollArea({
  className,
  children,
  viewportRef,
  sideways = false,
  ...props
}: React.ComponentProps<typeof ScrollAreaPrimitive.Root> & {
  viewportRef?: React.Ref<HTMLDivElement>;
  /** Whether the content also scrolls sideways, as zoomed-in pages do. */
  sideways?: boolean;
}) {
  return (
    <ScrollAreaPrimitive.Root data-slot="scroll-area" type="scroll" scrollHideDelay={2000} className={cn('relative overflow-hidden', className)} {...props}>
      <ScrollAreaPrimitive.Viewport ref={viewportRef} data-slot="scroll-area-viewport" className="size-full outline-none [&>div]:!block">
        {children}
      </ScrollAreaPrimitive.Viewport>
      <ScrollAreaPrimitive.Scrollbar
        data-slot="scroll-area-scrollbar"
        orientation="vertical"
        className="flex w-[14px] touch-none p-1 transition-opacity duration-300 select-none data-[state=hidden]:opacity-0"
      >
        <ScrollAreaPrimitive.Thumb className="relative flex-1 rounded-full bg-[var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-[var(--border-hover)]" />
      </ScrollAreaPrimitive.Scrollbar>
      {sideways && (
        <ScrollAreaPrimitive.Scrollbar
          data-slot="scroll-area-scrollbar"
          orientation="horizontal"
          className="flex h-[14px] touch-none flex-col p-1 transition-opacity duration-300 select-none data-[state=hidden]:opacity-0"
        >
          <ScrollAreaPrimitive.Thumb className="relative flex-1 rounded-full bg-[var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-[var(--border-hover)]" />
        </ScrollAreaPrimitive.Scrollbar>
      )}
    </ScrollAreaPrimitive.Root>
  );
}

export { ScrollArea };
