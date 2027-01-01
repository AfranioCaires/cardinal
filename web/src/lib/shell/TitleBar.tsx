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

/** A key cap as the desktop draws shortcuts: mono, faint, one per key. */
export function Keys({ keys, boxed = false, className }: { keys: string[]; boxed?: boolean; className?: string }) {
  return (
    <span className={cn('flex flex-none items-center gap-1', className)}>
      {keys.map((key) => (
        <kbd key={key} className={cn('font-mono text-[11px] leading-4 tracking-wide text-faint', boxed && 'rounded-[4px] px-1 leading-[18px] shadow-[inset_0_0_0_1px_var(--hairline-strong)]')}>
          {key}
        </kbd>
      ))}
    </span>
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
}: {
  tabs: Tab[];
  active: string;
  onSelect: (key: string) => void;
  onClose: (key: string) => void;
  onNew: () => void;
  onCommands: () => void;
}) {
  const workspace = tr('workspace.space_default_name');
  return (
    <div className="flex h-full min-w-0 flex-1 items-center gap-3">
      <span className="grid size-7 flex-none place-items-center text-foreground">
        <Icon svg={deskIcons.mark} size={18} />
      </span>
      <DropdownMenu>
        <DropdownMenuTrigger className="flex h-7 flex-none items-center gap-1 rounded-md px-2 text-[13px] text-foreground outline-none transition-colors duration-[120ms] hover:bg-accent focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)] data-[state=open]:bg-accent">
          {workspace}
          <Icon svg={shellIcons.chevronDown} size={14} className="text-muted-foreground" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-auto rounded-md shadow-[var(--float-shadow),inset_0_0_0_1px_var(--hairline)]">
          <DropdownMenuItem className="h-7 gap-2 pr-1 text-[12px] [&_svg]:size-full">
            <span className="flex-1 pr-4">{workspace}</span>
            <Keys keys={['Ctrl', 'Alt', '1']} boxed />
            <Icon svg={shellIcons.check} size={14} className="text-foreground" />
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {tabs.length > 0 && (
        <Tabs value={active} onValueChange={onSelect} className="min-w-0">
          <TabsList className="overflow-hidden">
            {tabs.map((tab) => (
              <TabsTrigger key={tab.key} value={tab.key} className="group max-w-[240px] flex-none">
                {tab.home ? (
                  <Icon svg={shellIcons.home} size={14} />
                ) : (
                  <span className="font-mono text-[11px] tracking-wide text-faint uppercase">{tab.chip}</span>
                )}
                <span className="truncate">{tab.title}</span>
                <span
                  role="button"
                  tabIndex={-1}
                  aria-label={tr('menu.close_tab')}
                  className="grid size-4 flex-none place-items-center rounded-sm text-muted-foreground hover:bg-pressed"
                  onPointerDown={(event) => event.stopPropagation()}
                  onClick={(event) => {
                    event.stopPropagation();
                    onClose(tab.key);
                  }}
                >
                  {tab.dirty && <i className="size-1.5 rounded-full bg-current group-hover:hidden" />}
                  <span className={cn(tab.dirty && 'hidden group-hover:block')}>
                    <Icon svg={deskIcons.close} size={12} />
                  </span>
                </span>
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
      )}
      {tabs.length > 0 && (
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              className="grid size-7 flex-none place-items-center rounded-md text-foreground transition-colors duration-[120ms] hover:bg-accent"
              aria-label={tr('shell.new_tab_tip')}
              onClick={onNew}
            >
              <Icon svg={shellIcons.plus} size={16} />
            </button>
          </TooltipTrigger>
          <TooltipContent side="bottom">{tr('shell.new_tab_tip')}</TooltipContent>
        </Tooltip>
      )}
      <button
        className="ml-auto flex h-7 w-44 flex-none items-center gap-2 rounded-md bg-card px-2 text-[12px] text-muted-foreground shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-accent"
        onClick={onCommands}
      >
        <Icon svg={shellIcons.search} size={14} />
        <span className="flex-1 text-left">{tr('shell.commands')}</span>
        <Keys keys={['Ctrl', 'K']} />
      </button>
    </div>
  );
}
