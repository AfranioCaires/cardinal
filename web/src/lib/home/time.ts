import { tr } from '../i18n';

const MINUTE = 60_000;
const DAY = 86_400_000;

function midnight(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

/** How long ago a file changed at `edited` (Unix seconds), seen at `now`, in the words of its row; `null` if unknown. */
export function editedLabel(edited: number, now: Date = new Date()): string | null {
  if (!edited) return null;
  const then = new Date(edited * 1000);
  const minutes = Math.max(0, Math.floor((now.getTime() - then.getTime()) / MINUTE));
  const days = Math.max(0, Math.round((midnight(now) - midnight(then)) / DAY));
  if (minutes === 0) return tr('phone.edited_now');
  if (minutes < 60) return tr('phone.edited_minutes', { n: minutes });
  if (days === 0) return tr('phone.edited_hours', { n: Math.floor(minutes / 60) });
  if (days === 1) return tr('phone.edited_yesterday');
  if (days < 7) return tr('phone.edited_days', { n: days });
  const month = tr('about.notes.months').split(' ')[then.getMonth()] ?? '';
  return then.getFullYear() === now.getFullYear()
    ? tr('phone.edited_on', { day: then.getDate(), month })
    : tr('phone.edited_on_year', { day: then.getDate(), month, year: then.getFullYear() });
}

/** `size`, in characters as the browser counts its room, in KB below a megabyte and in MB with one decimal above. */
export function megabytes(size: number): string {
  const MEGABYTE = 1024 * 1024;
  if (size < MEGABYTE) return `${Math.ceil(size / 1024)} KB`;
  return `${(size / MEGABYTE).toFixed(1)} MB`.replace('.', tr('phone.decimal_mark'));
}
