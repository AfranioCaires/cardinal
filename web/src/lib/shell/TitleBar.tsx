import type { ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';
import { deskIcons } from '../desk/icons';
import { tr } from '../i18n';
import { shellIcons } from './icons';

/** An open file's tab: `home` is the start screen's. */
export interface Tab {
  key: string;
  chip: string;
  title: string;
  dirty: boolean;
  home?: boolean;
}

/** A shortcut as the desktop draws it: mono, one per key, as the book's key chips (ui::kbd) when `boxed`. */
export function Keys({ keys, boxed = false, className }: { keys: string[]; boxed?: boolean; className?: string }) {
  return (
    <span className={cn('flex flex-none items-center gap-1', className)}>
      {keys.map((key) => (
        <kbd
          key={key}
          className={cn(
            'font-mono text-[11px] leading-[14px]',
            boxed ? 'flex h-5 min-w-5 items-center justify-center rounded-[4px] border border-[var(--hairline)] bg-recessed px-1 text-muted-foreground' : 'text-faint',
          )}
        >
          {key}
        </kbd>
      ))}
    </span>
  );
}

/**
 * A text button of the title bar (ui::bar_button): as tall as the bar's other controls, Control type, 8 px from its
 * edge, `primary` filled in ink and otherwise outlined (Kind::Quiet).
 */
export function barButton(primary: boolean) {
  return cn(
    'flex h-6 flex-none items-center rounded-[8px] px-2 text-[12.5px] leading-4 font-medium transition-colors duration-[120ms] disabled:opacity-50',
    primary ? 'bg-primary text-primary-foreground hover:bg-[var(--primary-hover)]' : 'border border-[var(--hairline-strong)] bg-[var(--chrome)] px-[7px] hover:bg-[var(--hover)]',
  );
}

/** The brand mark as the desktop paints it in the title bar (shell/titlebar.rs): 13 px tall, the bar in the accent. */
function BrandMark() {
  const line = { strokeWidth: 5, strokeLinecap: 'round' as const };
  return (
    <svg width={(13 * 57) / 45} height={13} viewBox="3.5 9.5 57 45" aria-hidden="true" className="block">
      <path d="M6 32H34L58 12M34 32H58M34 32L58 52" fill="none" stroke="var(--text)" strokeLinejoin="round" {...line} />
      <path d="M20 22V42" stroke="var(--accent)" {...line} />
    </svg>
  );
}

/** The row over the desk: the workspace menu, the open files' tabs, a new tab and the command palette's button. */
export function TitleBar({
  tabs,
  active,
  onSelect,
  onClose,
  onNew,
  onCommands,
  space,
  onRenameSpace,
  actions,
}: {
  tabs: Tab[];
  active: string;
  onSelect: (key: string) => void;
  onClose: (key: string) => void;
  onNew: () => void;
  onCommands: () => void;
  /** The workspace's name; right-clicking it in the menu renames it, as on the desktop. */
  space?: string;
  onRenameSpace?: () => void;
  /** The buttons after the command palette's, such as the open diagram's main action. */
  actions?: ReactNode;
}) {
  const workspace = space ?? tr('workspace.space_default_name');
  const alone = tabs.length === 0;
  return (
    <div className="flex h-full min-w-0 flex-1 items-center gap-3 pr-4 font-ui">
      <span className="flex h-6 flex-none items-center px-1.5">
        <BrandMark />
      </span>
      <DropdownMenu>
        <DropdownMenuTrigger
          className={cn(
            'flex h-6 flex-none items-center gap-1 rounded-[7px] pr-1.5 pl-2.5 text-[12.5px] leading-4 outline-none transition-colors duration-[120ms] hover:bg-[var(--hover)] focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] data-[state=open]:bg-[var(--hover)]',
            alone ? 'font-medium text-foreground' : 'text-muted-foreground',
          )}
        >
          <span className="max-w-[130px] truncate">{workspace}</span>
          <Icon svg={shellIcons.chevronDown} size={12} className="text-muted-foreground" />
        </DropdownMenuTrigger>
        <DropdownMenuContent desk align="start" alignOffset={-8} sideOffset={2}>
          <DropdownMenuItem
            desk
            onContextMenu={(event) => {
              if (!onRenameSpace) return;
              event.preventDefault();
              onRenameSpace();
            }}
          >
            <span className="flex-1 pr-4 whitespace-nowrap">{workspace}</span>
            <Keys keys={['Ctrl', 'Alt', '1']} boxed />
            <Icon svg={shellIcons.check} size={14} className="text-foreground" />
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {!alone && (
        <span className="flex min-w-0 items-center gap-1">
          <Tabs value={active} onValueChange={onSelect} className="min-w-0">
            <TabsList className="h-[26px] gap-1 overflow-hidden px-1">
              {tabs.map((tab) => (
                <TabsTrigger
                  key={tab.key}
                  value={tab.key}
                  className="group h-6 max-w-[220px] min-w-[128px] shrink gap-1 rounded-[7px] pr-1 pl-2 text-[12.5px] leading-4 hover:bg-[var(--hover)] data-[state=active]:bg-selected"
                >
                  {tab.home ? (
                    <Icon svg={shellIcons.home} size={15} />
                  ) : (
                    <span className="flex h-5 flex-none items-center rounded-[4px] bg-recessed px-2 font-mono text-[11px] leading-[14px] text-muted-foreground">{tab.chip}</span>
                  )}
                  <span className="min-w-0 flex-1 truncate text-left">{tab.title}</span>
                  <span
                    role="button"
                    tabIndex={-1}
                    aria-label={tr('menu.close_tab')}
                    className="grid size-5 flex-none place-items-center rounded-[4px] text-muted-foreground hover:bg-[var(--hover)]"
                    onPointerDown={(event) => event.stopPropagation()}
                    onClick={(event) => {
                      event.stopPropagation();
                      onClose(tab.key);
                    }}
                  >
                    {tab.dirty && <i className="size-[7px] rounded-[4px] bg-current group-hover:hidden" />}
                    <span className={cn(tab.dirty && 'hidden group-hover:block')}>
                      <Icon svg={deskIcons.close} size={12} />
                    </span>
                  </span>
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                className="grid size-6 flex-none place-items-center rounded-[8px] text-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)]"
                aria-label={tr('shell.new_tab_tip')}
                onClick={onNew}
              >
                <Icon svg={shellIcons.plus} size={15} />
              </button>
            </TooltipTrigger>
            <TooltipContent side="bottom">{tr('shell.new_tab_tip')}</TooltipContent>
          </Tooltip>
        </span>
      )}
      <button
        className="ml-auto flex h-6 w-44 flex-none items-center gap-[3.25px] rounded-[8px] border border-[var(--hairline-strong)] bg-panel pr-2 pl-[7px] text-[11.375px] leading-4 text-muted-foreground transition-colors duration-[120ms] hover:bg-[var(--hover)]"
        onClick={onCommands}
      >
        <Icon svg={shellIcons.search} size={15} />
        <span className="min-w-0 flex-1 truncate text-left">{tr('shell.commands')}</span>
        <span className="flex flex-none items-center gap-[3px] font-mono text-[11px] leading-[14px]">
          <span>Ctrl</span>
          <span>K</span>
        </span>
      </button>
      {actions && <span className="ml-1 flex flex-none items-center gap-2">{actions}</span>}
    </div>
  );
}
