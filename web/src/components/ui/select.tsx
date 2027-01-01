import { Select as SelectPrimitive } from 'radix-ui';
import type * as React from 'react';
import { Icon } from '@/components/icon';
import { cn } from '@/lib/utils';
import { closeFocus, noteOpener } from './focus';
import chevron from '../../../../crates/cardinal/assets/ui-icons/chevron-down.svg?raw';

// shadcn's select at the desktop's measures: a 28 px field, its list floating under it.

function Select(props: React.ComponentProps<typeof SelectPrimitive.Root>) {
  return <SelectPrimitive.Root data-slot="select" {...props} />;
}

function SelectValue(props: React.ComponentProps<typeof SelectPrimitive.Value>) {
  return <SelectPrimitive.Value data-slot="select-value" {...props} />;
}

function SelectTrigger({ className, children, onPointerDown, onKeyDown, ...props }: React.ComponentProps<typeof SelectPrimitive.Trigger>) {
  return (
    <SelectPrimitive.Trigger
      {...noteOpener({ onPointerDown, onKeyDown })}
      data-slot="select-trigger"
      className={cn(
        'flex h-7 w-full min-w-0 items-center gap-2 rounded-md border border-input bg-background px-2 text-left text-[13px] leading-5 text-foreground outline-none transition-colors duration-[120ms] hover:border-[var(--border-hover)] focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] data-[placeholder]:text-faint [&>span]:min-w-0 [&>span]:flex-1 [&>span]:truncate',
        className,
      )}
      {...props}
    >
      {children}
      <SelectPrimitive.Icon asChild>
        <Icon svg={chevron} size={14} className="text-muted-foreground" />
      </SelectPrimitive.Icon>
    </SelectPrimitive.Trigger>
  );
}

function SelectContent({ className, children, position = 'popper', onCloseAutoFocus, ...props }: React.ComponentProps<typeof SelectPrimitive.Content>) {
  return (
    <SelectPrimitive.Portal>
      <SelectPrimitive.Content
        data-slot="select-content"
        position={position}
        onCloseAutoFocus={onCloseAutoFocus ?? closeFocus}
        sideOffset={4}
        className={cn(
          'z-50 max-h-[min(360px,var(--radix-select-content-available-height))] min-w-[var(--radix-select-trigger-width)] overflow-y-auto rounded-lg bg-popover p-1 text-popover-foreground shadow-[var(--float-shadow)] data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:duration-[120ms] motion-reduce:animate-none',
          className,
        )}
        {...props}
      >
        <SelectPrimitive.Viewport>{children}</SelectPrimitive.Viewport>
      </SelectPrimitive.Content>
    </SelectPrimitive.Portal>
  );
}

function SelectItem({
  className,
  children,
  indicator,
  ...props
}: React.ComponentProps<typeof SelectPrimitive.Item> & { indicator?: React.ReactNode }) {
  return (
    <SelectPrimitive.Item
      data-slot="select-item"
      className={cn(
        'flex h-7 cursor-default items-center gap-2 rounded-[var(--radius-row)] px-2 text-[13px] leading-5 outline-none select-none data-[highlighted]:bg-accent data-[state=checked]:font-medium',
        className,
      )}
      {...props}
    >
      <SelectPrimitive.ItemText>{children}</SelectPrimitive.ItemText>
      {indicator && <SelectPrimitive.ItemIndicator className="flex">{indicator}</SelectPrimitive.ItemIndicator>}
    </SelectPrimitive.Item>
  );
}

export { Select, SelectContent, SelectItem, SelectTrigger, SelectValue };
