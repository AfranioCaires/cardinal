import { useEffect, useState } from 'react';
import { Icon } from '@/components/icon';
import { Dialog, DialogClose, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { spaceNameOf, spaceRenamed } from '../core';
import { saveEntry, storedEntry } from '../files/store';
import { tr } from '../i18n';
import { shellIcons } from './icons';

/** The entries of the GPUI web build's one workspace: its manifest and the user's templates. */
const SPACE = 'space.json';
export const TEMPLATES = 'templates.json';

/** The workspace's name, as stored. */
export function spaceName(): string {
  return spaceNameOf(storedEntry(SPACE) ?? '');
}

/** The desktop's Rename workspace dialog: a name field, then Cancel and Rename. */
export function SpaceNameDialog({ open, name, onOpenChange, onRename }: { open: boolean; name: string; onOpenChange: (open: boolean) => void; onRename: (name: string) => void }) {
  const [typed, setTyped] = useState(name);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    setTyped(name);
    setFailure(null);
  }, [name, open]);

  function rename() {
    if (!typed.trim()) return;
    try {
      saveEntry(SPACE, spaceRenamed(storedEntry(SPACE) ?? '', typed));
      onRename(spaceName());
    } catch (error) {
      setFailure(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="w-[440px] gap-0 bg-panel" aria-describedby={undefined}>
        <header className="flex flex-none items-center px-5 pt-[21px] pb-[9px]">
          <DialogTitle className="flex-1">{tr('workspace.space_rename_title')}</DialogTitle>
          <DialogClose className="-my-1 grid size-7 place-items-center rounded-[8px] transition-colors duration-[120ms] hover:bg-[var(--hover)]" aria-label={tr('settings.close')}>
            <Icon svg={shellIcons.close} size={15} />
          </DialogClose>
        </header>
        <form
          className="flex flex-col gap-1 px-5"
          onSubmit={(event) => {
            event.preventDefault();
            rename();
          }}
        >
          <label className="text-[11.5px] leading-4 text-muted-foreground" htmlFor="space-name">
            {tr('workspace.space_name_label')}
          </label>
          <input
            id="space-name"
            autoFocus
            value={typed}
            placeholder={tr('workspace.space_name_placeholder')}
            onChange={(event) => setTyped(event.currentTarget.value)}
            className="h-7 rounded-md border border-input bg-background px-2 text-[13px] outline-none transition-colors duration-[120ms] hover:border-[var(--border-hover)] focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]"
          />
          {failure && <span className="text-[12.5px] text-[var(--danger)]">{failure}</span>}
        </form>
        <footer className="flex justify-end gap-2 px-5 pt-6 pb-5">
          <DialogClose className="h-7 rounded-[8px] px-3 text-[12.5px] font-medium shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-[var(--hover)]">
            {tr('shell.cancel')}
          </DialogClose>
          <button
            className="h-7 rounded-[8px] bg-primary px-3 text-[12.5px] font-medium text-primary-foreground transition-colors duration-[120ms] hover:bg-[var(--primary-hover)] disabled:opacity-50"
            disabled={!typed.trim()}
            onClick={rename}
          >
            {tr('workspace.space_rename_ok')}
          </button>
        </footer>
      </DialogContent>
    </Dialog>
  );
}
