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

export type SettingsPage = 'appearance' | 'language' | 'credits' | 'about';

const PAGES: { page: SettingsPage; key: string; icon: string }[] = [
  { page: 'appearance', key: 'settings.page.appearance', icon: shellIcons.palette },
  { page: 'language', key: 'settings.page.language', icon: shellIcons.globe },
  { page: 'credits', key: 'settings.page.credits', icon: shellIcons.bookOpen },
  { page: 'about', key: 'settings.page.about', icon: shellIcons.info },
];

const MODES: Mode[] = ['light', 'dark', 'system'];

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col">
      <h3 className="border-b border-border pb-2 text-[13px] font-semibold">{title}</h3>
      {children}
    </section>
  );
}

function Row({ label, children, last = false }: { label: string; children: ReactNode; last?: boolean }) {
  return (
    <div className={cn('flex min-h-12 items-center gap-4 py-2', !last && 'border-b border-border')}>
      <span className="flex-1 text-[13px] font-medium">{label}</span>
      {children}
    </div>
  );
}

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
            className="h-8 w-auto gap-0.5 p-0.5"
            aria-label={tr('settings.mode')}
          >
            {MODES.map((entry) => (
              <ToggleGroupItem key={entry} value={entry} className="px-2.5 text-[13px]">
                {tr(`themes.mode.${entry}`)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </Row>
        <div className="flex flex-col gap-3 py-3">
          <div className="flex items-center">
            <span className="flex-1 text-[13px] font-medium">{tr('settings.accent')}</span>
            <span className="text-[13px] text-muted-foreground">{chosen?.label}</span>
          </div>
          <div className="flex flex-wrap gap-3" role="radiogroup" aria-label={tr('settings.accent')}>
            {accents.map((swatch) => {
              const on = swatch.id === chosen?.id;
              return (
                <button
                  key={swatch.id}
                  role="radio"
                  aria-checked={on}
                  aria-label={swatch.label}
                  title={swatch.label}
                  className={cn('grid size-7 place-items-center rounded-full transition-shadow duration-[120ms]', on && 'shadow-[0_0_0_2px_var(--chrome),0_0_0_3.5px_var(--text)]')}
                  style={{ background: swatch.accent, color: swatch.on }}
                  onClick={() => onAccent(swatch.id)}
                >
                  {on && <Icon svg={shellIcons.check} size={14} />}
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
            {rows.map(([name, license, site], i) => (
              <Row key={name} label={name} last={i === rows.length - 1}>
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
          <Row label={tr('about.project_page')} last>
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
      <DialogContent className="grid h-[640px] w-[880px] grid-cols-[208px_minmax(0,1fr)]" aria-describedby={undefined}>
        <nav className="flex flex-col gap-1 border-r border-border bg-[var(--panel)] p-2">
          <DialogTitle className="px-2 pt-2 pb-3 text-[13px]">{tr('settings.title')}</DialogTitle>
          {PAGES.map((entry) => (
            <button
              key={entry.page}
              className={cn(
                'flex h-8 items-center gap-2.5 rounded-md px-2 text-[13px] transition-colors duration-[120ms]',
                page === entry.page ? 'bg-recessed font-medium text-foreground' : 'text-foreground hover:bg-accent',
              )}
              onClick={() => onPage(entry.page)}
            >
              <Icon svg={entry.icon} size={14} className="text-muted-foreground" />
              {tr(entry.key)}
            </button>
          ))}
        </nav>
        <div className="flex min-h-0 flex-col">
          <header className="flex h-14 flex-none items-center gap-3 px-5">
            <h2 className="flex-1 text-[15px] font-semibold">{title}</h2>
            <kbd className="rounded-sm bg-recessed px-1.5 font-mono text-[11px] leading-5 text-muted-foreground">{tr('settings.close_key')}</kbd>
            <DialogClose className="grid size-7 place-items-center rounded-md transition-colors duration-[120ms] hover:bg-accent" aria-label={tr('settings.close')}>
              <Icon svg={shellIcons.close} size={16} />
            </DialogClose>
          </header>
          <div className="min-h-0 flex-1 overflow-y-auto px-5 pb-6">{body}</div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
