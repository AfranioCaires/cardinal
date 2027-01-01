import { useEffect, useRef, useState } from 'react';
import { Icon } from '@/components/icon';
import { Sheet, useSheet } from '@/components/sheet';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Separator } from '@/components/ui/separator';
import type { Shelf } from '../files/shelf';
import { tr } from '../i18n';
import { cn } from '@/lib/utils';
import * as icons from './icons';
import { LIST_SHEET } from './NewSheet';

const ACTION =
  'flex h-[52px] w-full items-center gap-3.5 px-4 text-left text-base leading-[22px] text-foreground transition-colors duration-[120ms] [-webkit-tap-highlight-color:transparent] active:bg-accent';

/** The actions on one stored file: rename it, duplicate it, or delete it after asking. */
export function ManageSheet({ shelf, id, onClose }: { shelf: Shelf; id: number; onClose: () => void }) {
  // The name the file had when the sheet opened, kept while the sheet goes down after a rename.
  const [title] = useState(() => shelf.find(id)?.title ?? '');
  return (
    <Sheet title={title} onClose={onClose} className={LIST_SHEET}>
      <Steps shelf={shelf} id={id} title={title} />
    </Sheet>
  );
}

function Steps({ shelf, id, title }: { shelf: Shelf; id: number; title: string }) {
  const { close } = useSheet();
  const [step, setStep] = useState<'actions' | 'rename' | 'delete'>('actions');
  const [name, setName] = useState('');
  const field = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (step !== 'rename') return;
    field.current?.focus();
    field.current?.select();
  }, [step]);

  if (step === 'actions') {
    return (
      <div className="flex flex-col">
        <button
          className={ACTION}
          onClick={() => {
            setName(title);
            setStep('rename');
          }}
        >
          <Icon svg={icons.pencil} className="text-muted-foreground" />
          <span>{tr('phone.rename')}</span>
        </button>
        <button
          className={ACTION}
          onClick={() => {
            shelf.duplicate(id);
            close();
          }}
        >
          <Icon svg={icons.copy} className="text-muted-foreground" />
          <span>{tr('phone.duplicate')}</span>
        </button>
        <Separator className="mx-4 my-1 w-auto" />
        <button className={cn(ACTION, 'text-destructive')} onClick={() => setStep('delete')}>
          <Icon svg={icons.trash} />
          <span>{tr('phone.delete')}</span>
        </button>
      </div>
    );
  }

  if (step === 'rename') {
    return (
      <form
        className="flex flex-col gap-2 px-4"
        onSubmit={(event) => {
          event.preventDefault();
          shelf.rename(id, name);
          close();
        }}
      >
        <Input ref={field} value={name} onChange={(event) => setName(event.currentTarget.value)} aria-label={tr('phone.rename')} enterKeyHint="done" autoComplete="off" />
        <Button type="submit">{tr('phone.done')}</Button>
      </form>
    );
  }

  return (
    <div className="flex flex-col gap-2 px-4">
      <p className="m-0 text-[15px] leading-[22px] text-muted-foreground">{tr('phone.delete_detail')}</p>
      <div className="flex gap-2 [&>*]:flex-1">
        <Button variant="secondary" onClick={close}>
          {tr('phone.cancel')}
        </Button>
        <Button
          variant="destructive"
          onClick={() => {
            shelf.remove(id);
            close();
          }}
        >
          {tr('phone.delete')}
        </Button>
      </div>
    </div>
  );
}
