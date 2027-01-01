import { useMemo, useState } from 'react';
import { Icon } from '@/components/icon';
import { Dialog, DialogClose, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { cn } from '@/lib/utils';
import { exportFile, exportFormats, type ExportFormat } from '../core';
import { tr } from '../i18n';
import { shellIcons } from './icons';

/** How many times its own size a PNG is drawn, as the desktop's default export scale. */
const PNG_SCALE = 2;

/** Hands `blob` to the browser as a download called `name`. */
export function download(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** The SVG document `svg` drawn at `scale` times its size, as PNG. */
export function rasterized(svg: Uint8Array, scale: number): Promise<Blob> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(new Blob([svg as BlobPart], { type: 'image/svg+xml' }));
    const image = new Image();
    image.onload = () => {
      URL.revokeObjectURL(url);
      const canvas = document.createElement('canvas');
      canvas.width = Math.max(1, Math.round(image.naturalWidth * scale));
      canvas.height = Math.max(1, Math.round(image.naturalHeight * scale));
      const ctx = canvas.getContext('2d');
      if (!ctx) return reject(new Error('canvas'));
      ctx.drawImage(image, 0, 0, canvas.width, canvas.height);
      canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('png'))));
    };
    image.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error('svg'));
    };
    image.src = url;
  });
}

/** Saves diagram `model` of the `.cardinal` file `bytes`, called `title`, in format `format`, as a download. */
export async function exportAs(bytes: Uint8Array, model: string, title: string, format: ExportFormat) {
  const out = exportFile(bytes, model, format.id);
  const blob = format.id === 'png' ? await rasterized(out, PNG_SCALE) : new Blob([out as BlobPart]);
  download(blob, `${title}.${format.ext}`);
}

/** The formats the open diagram saves to, one to pick, saved as a download. */
export function ExportDialog({
  open,
  bytes,
  model,
  title,
  onOpenChange,
  onFailed,
}: {
  open: boolean;
  bytes: Uint8Array | null;
  model: string;
  title: string;
  onOpenChange: (open: boolean) => void;
  onFailed: (error: unknown) => void;
}) {
  const formats = useMemo(() => {
    if (!bytes) return [];
    try {
      return exportFormats(bytes, model);
    } catch (error) {
      console.error(error);
      return [];
    }
  }, [bytes, model]);
  const [chosen, setChosen] = useState('png');
  const format = formats.find((entry) => entry.id === chosen) ?? formats[0];

  async function save() {
    if (!bytes || !format) return;
    try {
      await exportAs(bytes, model, title, format);
      onOpenChange(false);
    } catch (error) {
      onFailed(error);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="w-[440px] bg-panel" aria-describedby={undefined} onOpenAutoFocus={(event) => event.preventDefault()}>
        <header className="flex flex-none items-center px-5 pt-[21px] pb-[9px]">
          <DialogTitle className="flex-1">{tr('paper.export.label')}</DialogTitle>
          <DialogClose className="-my-1 grid size-7 place-items-center rounded-[8px] transition-colors duration-[120ms] hover:bg-[var(--hover)]" aria-label={tr('settings.close')}>
            <Icon svg={shellIcons.close} size={15} />
          </DialogClose>
        </header>
        <div className="flex flex-col gap-1.5 px-5">
          <span className="text-[11.5px] leading-4 text-muted-foreground">{tr('canvas.export_format')}</span>
          <div className="flex max-h-[360px] flex-col overflow-y-auto rounded-[8px] bg-[var(--raised)] p-1 shadow-[inset_0_0_0_1px_var(--hairline-strong)]" role="radiogroup" aria-label={tr('canvas.export_format')}>
            {formats.map((entry) => {
              const on = entry.id === format?.id;
              return (
                <button
                  key={entry.id}
                  role="radio"
                  aria-checked={on}
                  className={cn('flex h-7 flex-none items-center gap-2 rounded-[8px] px-2 text-left text-[12.5px] transition-colors duration-[120ms]', on ? 'bg-selected' : 'hover:bg-[var(--hover)]')}
                  onClick={() => setChosen(entry.id)}
                  onDoubleClick={() => void save()}
                >
                  <span className="flex-1 truncate">{entry.label}</span>
                  <span className="font-mono text-[11px] text-faint">.{entry.ext}</span>
                  <span className="grid w-4 place-items-center">{on && <Icon svg={shellIcons.check} size={15} />}</span>
                </button>
              );
            })}
          </div>
        </div>
        <footer className="flex justify-end gap-2 px-5 pt-6 pb-5">
          <DialogClose className="h-7 rounded-[8px] px-3 text-[12.5px] font-medium shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-[var(--hover)]">
            {tr('canvas.export_cancel')}
          </DialogClose>
          <button
            className="flex h-7 items-center gap-1 rounded-[8px] bg-primary px-3 text-[12.5px] font-medium text-primary-foreground transition-colors duration-[120ms] hover:bg-[var(--primary-hover)] disabled:opacity-50"
            disabled={!format}
            onClick={() => void save()}
          >
            <Icon svg={shellIcons.download} size={15} />
            {tr('canvas.export_save')}
          </button>
        </footer>
      </DialogContent>
    </Dialog>
  );
}
