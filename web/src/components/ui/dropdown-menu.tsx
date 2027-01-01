import { DropdownMenu as DropdownMenuPrimitive } from 'radix-ui';
import type * as React from 'react';
import { cn } from '@/lib/utils';
import { closeFocus, noteOpener } from './focus';

function DropdownMenu(props: React.ComponentProps<typeof DropdownMenuPrimitive.Root>) {
  return <DropdownMenuPrimitive.Root data-slot="dropdown-menu" {...props} />;
}

function DropdownMenuTrigger({ onPointerDown, onKeyDown, ...props }: React.ComponentProps<typeof DropdownMenuPrimitive.Trigger>) {
  return <DropdownMenuPrimitive.Trigger data-slot="dropdown-menu-trigger" {...props} {...noteOpener({ onPointerDown, onKeyDown })} />;
}

/** The desktop's popup menu (gpui-component's, as the title bar's menus draw it), in place of the phone's tall one. */
const DESK_MENU = 'w-auto min-w-[104px] rounded-[12px] font-ui shadow-[var(--float-shadow),inset_0_0_0_1px_var(--hairline)]';
const DESK_ITEM = 'h-7 gap-2 pr-1 text-[12px] whitespace-nowrap [&_svg]:size-full';

function DropdownMenuContent({
  className,
  sideOffset = 4,
  desk = false,
  onCloseAutoFocus,
  ...props
}: React.ComponentProps<typeof DropdownMenuPrimitive.Content> & { desk?: boolean }) {
  return (
    <DropdownMenuPrimitive.Portal>
      <DropdownMenuPrimitive.Content
        data-slot="dropdown-menu-content"
        sideOffset={sideOffset}
        onCloseAutoFocus={onCloseAutoFocus ?? closeFocus}
        className={cn(
          'z-50 flex w-[232px] flex-col rounded-lg bg-popover p-1 text-popover-foreground shadow-[var(--float-shadow)] outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:slide-in-from-top-1 data-[state=open]:duration-[140ms] motion-reduce:animate-none',
          desk && DESK_MENU,
          className,
        )}
        {...props}
      />
    </DropdownMenuPrimitive.Portal>
  );
}

function DropdownMenuItem({ className, desk = false, ...props }: React.ComponentProps<typeof DropdownMenuPrimitive.Item> & { desk?: boolean }) {
  return (
    <DropdownMenuPrimitive.Item
      data-slot="dropdown-menu-item"
      className={cn(
        "flex h-11 cursor-pointer items-center gap-3 rounded-[var(--radius-row)] px-2 text-base leading-5 text-foreground outline-none select-none active:bg-accent data-[highlighted]:bg-accent [&_svg]:size-5 [&_svg]:shrink-0 [&_svg]:text-muted-foreground",
        desk && DESK_ITEM,
        className,
      )}
      {...props}
    />
  );
}

export { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger };
