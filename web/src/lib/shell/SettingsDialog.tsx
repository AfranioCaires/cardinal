import { useMemo, useState, type ReactNode } from 'react';
import { Icon } from '@/components/icon';
import { Dialog, DialogClose, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { languageList, repository, swatches, version } from '../core';
import type { Mode } from '../files/store';
import { tr } from '../i18n';
import { CREDITS } from '../settings/Settings';
import { shellIcons } from './icons';
import { Keys } from './TitleBar';

export type SettingsPage = 'appearance' | 'language' | 'credits' | 'about';

const PAGES: { page: SettingsPage; key: string; icon: string }[] = [
  { page: 'appearance', key: 'settings.page.appearance', icon: shellIcons.palette },
  { page: 'language', key: 'settings.page.language', icon: shellIcons.globe },
  { page: 'credits', key: 'settings.page.credits', icon: shellIcons.bookOpen },
  { page: 'about', key: 'settings.page.about', icon: shellIcons.info },
];

const MODES: Mode[] = ['light', 'dark', 'system'];

// The desktop's settings (panels/settings.rs and settings/pages.rs): a heading over rows that each carry a hairline
// on top, a section apart.

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col">
      <h3 className="pb-1 text-[13px] leading-5 font-semibold">{title}</h3>
      {children}
    </section>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-12 items-center gap-4 border-t border-[var(--hairline)] py-2">
      <span className="min-w-0 flex-1 text-[13px] leading-5 font-medium">{label}</span>
      <span className="flex flex-none items-center gap-4">{children}</span>
    </div>
  );
}

/** The kit's small segmented track: 28 px recessed, the chosen option raised on a strong hairline, 12 px medium. */
const SEGMENTS = 'h-7 w-auto gap-[2px] rounded-[8px] bg-recessed p-[2px]';
const SEGMENT =
  'h-6 flex-none rounded-[6px] px-2 text-[12px] leading-4 font-medium data-[state=on]:bg-[var(--raised)] data-[state=on]:shadow-[inset_0_0_0_1px_var(--hairline-strong)]';

/** The desktop's settings window, with the pages that apply in a browser. */
export function SettingsDialog({
  open,
  page,
  mode,
  accent,
  language,
  dark,
  onOpenChange,
  onPage,
  onMode,
  onAccent,
  onLanguage,
}: {
  open: boolean;
  page: SettingsPage;
  mode: Mode;
  accent: string;
  language: string | null;
  dark: boolean;
  onOpenChange: (open: boolean) => void;
  onPage: (page: SettingsPage) => void;
  onMode: (mode: Mode) => void;
  onAccent: (accent: string) => void;
  onLanguage: (language: string | null) => void;
}) {
  const [query, setQuery] = useState('');
  const accents = useMemo(() => swatches(dark), [dark]);
  const chosen = accents.find((swatch) => swatch.id === accent) ?? accents[0];
  const languages = useMemo(() => languageList(), []);
  const title = tr(PAGES.find((entry) => entry.page === page)?.key ?? 'settings.title');

  let body: ReactNode;
  if (page === 'appearance') {
    body = (
      <Group title={tr('settings.interface')}>
        <Row label={tr('settings.mode')}>
          <ToggleGroup
            type="single"
            value={mode}
            onValueChange={(value) => value && onMode(value as Mode)}
            className={SEGMENTS}
            aria-label={tr('settings.mode')}
          >
            {MODES.map((entry) => (
              <ToggleGroupItem key={entry} value={entry} className={SEGMENT}>
                {tr(`themes.mode.${entry}`)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </Row>
        <div className="flex flex-col gap-1 border-t border-[var(--hairline)] py-3">
          <div className="flex items-center justify-between">
            <span className="text-[13px] leading-5 font-medium">{tr('settings.accent')}</span>
            <span className="text-[12.5px] leading-4 text-muted-foreground">{chosen?.label}</span>
          </div>
          <div className="flex flex-wrap gap-2" role="radiogroup" aria-label={tr('settings.accent')}>
            {accents.map((swatch) => {
              const on = swatch.id === chosen?.id;
              return (
                <button
                  key={swatch.id}
                  role="radio"
                  aria-checked={on}
                  aria-label={swatch.label}
                  title={swatch.label}
                  className={cn('grid size-7 place-items-center rounded-full border-2 transition-colors duration-[120ms]', on ? 'border-foreground' : 'border-transparent')}
                  onClick={() => onAccent(swatch.id)}
                >
                  <span className="grid size-[22px] place-items-center rounded-full" style={{ background: swatch.accent, color: swatch.on }}>
                    {on && <Icon svg={shellIcons.check} size={12} />}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      </Group>
    );
  } else if (page === 'language') {
    const shown = languages.filter((entry) => entry.name.toLowerCase().includes(query.trim().toLowerCase()));
    const option = (code: string | null, name: string) => (
      <button
        key={code ?? 'system'}
        role="radio"
        aria-checked={language === code}
        className="flex h-9 items-center rounded-md px-3 text-left text-[13px] transition-colors duration-[120ms] hover:bg-accent"
        onClick={() => onLanguage(code)}
      >
        <span className="flex-1">{name}</span>
        {language === code && <Icon svg={shellIcons.check} size={14} />}
      </button>
    );
    body = (
      <div className="flex flex-col gap-3">
        <label className="flex h-8 items-center gap-2 rounded-md px-2 text-muted-foreground shadow-[inset_0_0_0_1px_var(--hairline-strong)] focus-within:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]">
          <Icon svg={shellIcons.search} size={14} />
          <input
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
            placeholder={tr('settings.language_search')}
            className="h-full min-w-0 flex-1 bg-transparent text-[13px] text-foreground outline-none placeholder:text-muted-foreground"
          />
        </label>
        <div className="flex flex-col" role="radiogroup" aria-label={tr('settings.language')}>
          {!query && option(null, tr('settings.language_system'))}
          {shown.map((entry) => option(entry.code, entry.name))}
          {shown.length === 0 && <p className="px-3 py-2 text-[13px] text-muted-foreground">{tr('settings.language_none')}</p>}
        </div>
      </div>
    );
  } else if (page === 'credits') {
    body = (
      <div className="flex flex-col gap-6">
        {CREDITS.map(([key, rows]) => (
          <Group key={key} title={tr(key)}>
            {rows.map(([name, license, site]) => (
              <Row key={name} label={name}>
                <span className="text-[13px] text-muted-foreground">{license}</span>
                <a className="w-56 truncate text-right text-[13px] text-muted-foreground hover:text-foreground" href={`https://${site}`} target="_blank" rel="noreferrer">
                  {site}
                </a>
              </Row>
            ))}
          </Group>
        ))}
      </div>
    );
  } else {
    body = (
      <div className="flex flex-col gap-6">
        <div className="flex flex-col gap-1">
          <span className="text-[20px] leading-7 font-semibold">Cardinal</span>
          <span className="text-[13px] text-muted-foreground">{tr('about.tagline')}</span>
        </div>
        <Group title={tr('settings.page.about')}>
          <Row label={tr('phone.version')}>
            <span className="font-mono text-[12px] text-muted-foreground">{version()}</span>
          </Row>
          <Row label={tr('about.license')}>
            <span className="text-[13px] text-muted-foreground">{tr('about.license_value')}</span>
          </Row>
          <Row label={tr('about.project_page')}>
            <a className="text-[13px] text-muted-foreground hover:text-foreground" href={repository()} target="_blank" rel="noreferrer">
              {repository().replace(/^https?:\/\//, '')}
            </a>
          </Row>
        </Group>
      </div>
    );
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="grid h-[642px] w-[880px] grid-cols-[208px_minmax(0,1fr)] bg-panel font-ui" aria-describedby={undefined}>
        <nav className="flex flex-col gap-1 border-r border-[var(--hairline)] px-2 py-4">
          <DialogTitle className="px-2 pb-3 text-[13px] leading-5 font-semibold">{tr('settings.title')}</DialogTitle>
          {PAGES.map((entry) => {
            const on = page === entry.page;
            return (
              <button
                key={entry.page}
                className={cn(
                  'flex h-8 flex-none items-center gap-2 rounded-[7px] px-[10px] text-[11.375px] leading-[18px] font-medium transition-colors duration-[120ms]',
                  on ? 'bg-selected text-foreground' : 'text-muted-foreground hover:bg-[var(--hover)]',
                )}
                onClick={() => onPage(entry.page)}
              >
                <Icon svg={entry.icon} size={16} />
                {tr(entry.key)}
              </button>
            );
          })}
        </nav>
        <div className="flex min-h-0 flex-col">
          <header className="flex h-[60px] flex-none items-center justify-between px-5">
            <h2 className="text-[15px] leading-5 font-semibold">{title}</h2>
            <span className="flex items-center gap-2">
              <Keys keys={[tr('settings.close_key')]} boxed />
              <DialogClose className="grid size-7 place-items-center rounded-[8px] transition-colors duration-[120ms] hover:bg-[var(--hover)]" aria-label={tr('settings.close')}>
                <Icon svg={shellIcons.close} size={15} />
              </DialogClose>
            </span>
          </header>
          <div className="min-h-0 flex-1 overflow-y-auto px-5 pb-4">{body}</div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
