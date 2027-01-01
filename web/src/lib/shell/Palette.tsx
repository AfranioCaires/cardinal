import { Icon } from '@/components/icon';
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList } from '@/components/ui/command';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { fold } from '../core';
import { tr } from '../i18n';
import { shellIcons } from './icons';
import { Keys } from './TitleBar';

/** A line of the command palette. */
export interface PaletteCommand {
  id: string;
  label: string;
  keys?: string[];
  run: () => void;
}

/** Whether a command's label holds every word of `search`, ignoring case and accents: the desktop palette's match. */
function score(_value: string, search: string, keywords: string[] = []): number {
  const haystack = fold(keywords.join(' '));
  return fold(search)
    .split(/\s+/)
    .every((word) => haystack.includes(word))
    ? 1
    : 0;
}

/** The desktop's command palette (Ctrl K): every command, tool and file, found by typing. */
export function Palette({ open, commands, onOpenChange }: { open: boolean; commands: PaletteCommand[]; onOpenChange: (open: boolean) => void }) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="top-[90px] w-[560px] translate-y-0" aria-describedby={undefined}>
        <DialogTitle className="sr-only">{tr('shell.commands')}</DialogTitle>
        <Command filter={score} loop>
          <div className="flex items-center gap-[6px] border-b border-[var(--hairline-strong)] pl-[10px] text-muted-foreground">
            <Icon svg={shellIcons.search} size={18} />
            <div className="flex-1 [&>div]:border-0 [&>div]:pl-0">
              <CommandInput data-autofocus placeholder={tr('palette.placeholder')} />
            </div>
          </div>
          <CommandList>
            <CommandEmpty>{tr('palette.no_match')}</CommandEmpty>
            {commands.map((command) => (
              <CommandItem
                key={command.id}
                value={command.id}
                keywords={[command.label]}
                onSelect={() => {
                  onOpenChange(false);
                  command.run();
                }}
              >
                <span className="flex-1 truncate">{command.label}</span>
                {command.keys && <Keys keys={command.keys} boxed />}
              </CommandItem>
            ))}
          </CommandList>
        </Command>
      </DialogContent>
    </Dialog>
  );
}
