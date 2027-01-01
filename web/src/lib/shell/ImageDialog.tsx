import { useEffect, useMemo, useState } from 'react';
import { Icon } from '@/components/icon';
import { Dialog, DialogClose, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { Switch } from '@/components/ui/switch';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { embedInPng, exportImage } from '../core';
import { saveGroupSetting, storedGroup } from '../files/store';
import { tr } from '../i18n';
import { download, rasterized } from './ExportDialog';
import { shellIcons } from './icons';
import { EXPORT } from './SettingsDialog';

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

/** `key` counted for `n`, in the catalog's `.one` or `.other` form. */
function counted(key: string, n: number): string {
  return tr(`${key}.${n === 1 ? 'one' : 'other'}`, { n });
}

/** The kit's toggle row: the label, then a 28 by 16 switch. */
function Toggle({ label, on, onChange }: { label: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <label className="flex h-7 cursor-pointer items-center text-[12.5px] leading-4">
      <span className="flex-1">{label}</span>
      <Switch checked={on} aria-label={label} onCheckedChange={onChange} />
    </label>
  );
}

/** The desktop's image export: a preview, PNG or SVG, the whole diagram or the selection, the PNG's scale, a see-through
 * background and the editable diagram stored inside; the choices are remembered in `settings.json` as the desktop's are. */
export function ImageDialog({
  open,
  bytes,
  model,
  title,
  format: initial,
  selection,
  onOpenChange,
  onFailed,
}: {
  open: boolean;
  bytes: Uint8Array | null;
  model: string;
  title: string;
  format: ImageFormat;
  /** The ids of the elements selected on the canvas. */
  selection: number[];
  onOpenChange: (open: boolean) => void;
  onFailed: (error: unknown) => void;
}) {
  const [prefs, setPrefs] = useState(() => storedGroup('export', EXPORT));
  const [format, setFormat] = useState<ImageFormat>(initial);
  const [only, setOnly] = useState(false);
  const { scale, transparent, embed } = prefs;
  useEffect(() => {
    setFormat(initial);
    setOnly(false);
    setPrefs(storedGroup('export', EXPORT));
  }, [initial, open]);
  const picked = only ? selection : [];

  function remember<K extends keyof typeof EXPORT>(name: K, value: (typeof EXPORT)[K]) {
    setPrefs((all) => ({ ...all, [name]: value }));
    saveGroupSetting('export', name, value);
  }

  function choose(next: ImageFormat) {
    setFormat(next);
    remember('png', next === 'png');
  }

  /** The picture drawn with `withDiagram` deciding whether the diagram is stored inside, as the SVG saved is. */
  function drawn(withDiagram: boolean): string {
    if (!bytes) return '';
    try {
      return exportImage(bytes, model, { only: picked, transparent, embed: withDiagram });
    } catch (error) {
      console.error(error);
      return '';
    }
  }
  const svg = useMemo(() => drawn(false), [bytes, model, transparent, only, selection]);
  const size = useMemo(() => {
    const match = /width="([\d.]+)" height="([\d.]+)"/.exec(svg);
    return { w: Number(match?.[1] ?? 0), h: Number(match?.[2] ?? 0) };
  }, [svg]);
  const preview = useMemo(() => (svg ? URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' })) : ''), [svg]);
  useEffect(() => () => URL.revokeObjectURL(preview), [preview]);
  const factor = format === 'png' ? scale : 1;

  async function png(): Promise<Blob> {
    const plain = await rasterized(new TextEncoder().encode(svg), scale);
    if (!embed || !bytes) return plain;
    const stored = embedInPng(new Uint8Array(await plain.arrayBuffer()), bytes, model, picked);
    return new Blob([stored as BlobPart], { type: 'image/png' });
  }

  async function save() {
    try {
      download(format === 'png' ? await png() : new Blob([drawn(embed)], { type: 'image/svg+xml' }), `${title}.${format}`);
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
          <Segments value={format} options={[['png', 'PNG'], ['svg', 'SVG']]} onChange={choose} label={tr('canvas.export_format')} />
          <span className="text-[11.5px] leading-4 text-muted-foreground">{tr('canvas.export_content')}</span>
          <Segments
            value={only && selection.length > 0 ? 'selection' : 'whole'}
            options={[
              ['whole', tr('canvas.export_whole')],
              ['selection', selection.length === 0 ? tr('canvas.export_selection') : counted('canvas.export_selection_n', selection.length)],
            ]}
            onChange={(next) => setOnly(next === 'selection' && selection.length > 0)}
            label={tr('canvas.export_content')}
          />
          {format === 'png' && (
            <>
              <span className="text-[11.5px] leading-4 text-muted-foreground">{tr('canvas.export_scale')}</span>
              <Segments value={String(scale)} options={SCALES.map((entry) => [String(entry), `${entry}×`] as [string, string])} onChange={(next) => remember('scale', Number(next))} label={tr('canvas.export_scale')} />
            </>
          )}
        </div>
        <div className="mt-2 flex flex-col gap-2 px-5">
          <Toggle label={tr('canvas.export_transparent')} on={transparent} onChange={(next) => remember('transparent', next)} />
          <Toggle label={tr('canvas.export_embed')} on={embed} onChange={(next) => remember('embed', next)} />
        </div>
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
