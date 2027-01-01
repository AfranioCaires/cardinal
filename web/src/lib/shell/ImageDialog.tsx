import { useEffect, useMemo, useState } from 'react';
import { Icon } from '@/components/icon';
import { Dialog, DialogClose, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { exportImage } from '../core';
import { tr } from '../i18n';
import { download, rasterized } from './ExportDialog';
import { shellIcons } from './icons';

export type ImageFormat = 'png' | 'svg';

const SCALES = [1, 2, 3];

function Segments<T extends string>({ value, options, onChange, label }: { value: T; options: [T, string][]; onChange: (value: T) => void; label: string }) {
  return (
    <ToggleGroup type="single" value={value} onValueChange={(next) => next && onChange(next as T)} className="h-7 w-auto gap-[2px] justify-self-start rounded-[8px] bg-recessed p-[2px]" aria-label={label}>
      {options.map(([id, text]) => (
        <ToggleGroupItem key={id} value={id} className="h-6 flex-none rounded-[6px] px-2 text-[12px] leading-4 font-medium data-[state=on]:bg-[var(--raised)] data-[state=on]:shadow-[inset_0_0_0_1px_var(--hairline-strong)]">
          {text}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

/** The desktop's image export: a preview, PNG or SVG, the PNG's scale and a see-through background. */
export function ImageDialog({
  open,
  bytes,
  model,
  title,
  format: initial,
  onOpenChange,
  onFailed,
}: {
  open: boolean;
  bytes: Uint8Array | null;
  model: string;
  title: string;
  format: ImageFormat;
  onOpenChange: (open: boolean) => void;
  onFailed: (error: unknown) => void;
}) {
  const [format, setFormat] = useState<ImageFormat>(initial);
  const [scale, setScale] = useState(2);
  const [transparent, setTransparent] = useState(false);
  useEffect(() => setFormat(initial), [initial, open]);
  const svg = useMemo(() => {
    if (!bytes) return '';
    try {
      return exportImage(bytes, model, transparent);
    } catch (error) {
      console.error(error);
      return '';
    }
  }, [bytes, model, transparent]);
  const size = useMemo(() => {
    const match = /width="([\d.]+)" height="([\d.]+)"/.exec(svg);
    return { w: Number(match?.[1] ?? 0), h: Number(match?.[2] ?? 0) };
  }, [svg]);
  const preview = useMemo(() => (svg ? URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' })) : ''), [svg]);
  useEffect(() => () => URL.revokeObjectURL(preview), [preview]);
  const factor = format === 'png' ? scale : 1;

  async function png(): Promise<Blob> {
    return rasterized(new TextEncoder().encode(svg), scale);
  }

  async function save() {
    try {
      download(format === 'png' ? await png() : new Blob([svg], { type: 'image/svg+xml' }), `${title}.${format}`);
      onOpenChange(false);
    } catch (error) {
      onFailed(error);
    }
  }

  async function copy() {
    try {
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': png() })]);
      onOpenChange(false);
    } catch (error) {
      onFailed(error);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="w-[560px] gap-0 bg-panel" aria-describedby={undefined} onOpenAutoFocus={(event) => event.preventDefault()}>
        <header className="flex flex-none items-center px-5 pt-[21px] pb-[9px]">
          <DialogTitle className="flex-1">{tr('canvas.export_title')}</DialogTitle>
          <DialogClose className="-my-1 grid size-7 place-items-center rounded-[8px] transition-colors duration-[120ms] hover:bg-[var(--hover)]" aria-label={tr('settings.close')}>
            <Icon svg={shellIcons.close} size={15} />
          </DialogClose>
        </header>
        <div className="flex flex-col gap-2 px-5">
          <div
            className={cn(
              'grid h-[260px] place-items-center overflow-hidden rounded-md p-2 shadow-[inset_0_0_0_1px_var(--hairline-strong)]',
              transparent ? 'bg-[repeating-conic-gradient(#e5e5e5_0_25%,#ffffff_0_50%)] bg-[length:16px_16px]' : 'bg-[var(--panel)]',
            )}
          >
            {preview && <img src={preview} alt="" className="max-h-full max-w-full object-contain" />}
          </div>
          <span className="font-mono text-[11px] leading-4 text-muted-foreground">
            {tr('canvas.export_pixels', { w: Math.round(size.w * factor), h: Math.round(size.h * factor) })}
          </span>
        </div>
        <div className="grid grid-cols-[92px_1fr] items-center gap-x-4 gap-y-2 px-5 pt-[18px]">
          <span className="text-[11.5px] leading-4 text-muted-foreground">{tr('canvas.export_format')}</span>
          <Segments value={format} options={[['png', 'PNG'], ['svg', 'SVG']]} onChange={setFormat} label={tr('canvas.export_format')} />
          {format === 'png' && (
            <>
              <span className="text-[11.5px] leading-4 text-muted-foreground">{tr('canvas.export_scale')}</span>
              <Segments value={String(scale)} options={SCALES.map((entry) => [String(entry), `${entry}×`] as [string, string])} onChange={(next) => setScale(Number(next))} label={tr('canvas.export_scale')} />
            </>
          )}
        </div>
        <label className="mx-5 mt-2 flex h-7 cursor-pointer items-center text-[12.5px] leading-4">
          <span className="flex-1">{tr('canvas.export_transparent')}</span>
          <button
            role="switch"
            aria-checked={transparent}
            className={cn('relative h-4 w-7 rounded-full transition-colors duration-[120ms]', transparent ? 'bg-primary' : 'bg-[var(--hairline-strong)]')}
            onClick={() => setTransparent(!transparent)}
          >
            <span className={cn('absolute top-0.5 size-3 rounded-full bg-[var(--chrome)] transition-[left] duration-[120ms]', transparent ? 'left-3.5' : 'left-0.5')} />
          </button>
        </label>
        <footer className="flex items-center gap-2 px-5 pt-6 pb-5">
          <button className="h-7 rounded-[8px] px-3 text-[12.5px] font-medium shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-[var(--hover)]" onClick={() => void copy()}>
            {tr('canvas.export_copy')}
          </button>
          <DialogClose className="ml-auto h-7 rounded-[8px] px-3 text-[12.5px] font-medium shadow-[inset_0_0_0_1px_var(--hairline-strong)] transition-colors duration-[120ms] hover:bg-[var(--hover)]">
            {tr('canvas.export_cancel')}
          </DialogClose>
          <button
            className="h-7 rounded-[8px] bg-primary px-3 text-[12.5px] font-medium text-primary-foreground transition-colors duration-[120ms] hover:bg-[var(--primary-hover)] disabled:opacity-50"
            disabled={!svg}
            onClick={() => void save()}
          >
            {tr('canvas.export_save')}
          </button>
        </footer>
      </DialogContent>
    </Dialog>
  );
}
