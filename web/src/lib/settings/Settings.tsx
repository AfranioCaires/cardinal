import { useMemo } from 'react';
import { Icon } from '@/components/icon';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Progress } from '@/components/ui/progress';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { languageList, repository, version } from '../core';
import { BROWSER_ROOM, type Mode } from '../files/store';
import * as icons from '../home/icons';
import { megabytes } from '../home/time';
import { Values } from '../home/Values';
import { tr } from '../i18n';
import styles from './Settings.module.css';

export type Page = 'main' | 'language' | 'credits';

const MODES: { mode: Mode; key: string; icon: string }[] = [
  { mode: 'system', key: 'themes.mode.system', icon: icons.contrast },
  { mode: 'light', key: 'themes.mode.light', icon: icons.sun },
  { mode: 'dark', key: 'themes.mode.dark', icon: icons.moon },
];

/** The fonts, icons and libraries the app ships, as the desktop credits them (crates/cardinal/src/panels/settings/credits.rs). */
export const CREDITS: [string, [string, string, string][]][] = [
  [
    'settings.credits.fonts',
    [
      ['Inter', 'OFL 1.1', 'github.com/rsms/inter'],
      ['Geist', 'OFL 1.1', 'github.com/vercel/geist-font'],
      ['Ancolia Mono', 'MIT', 'github.com/AfranioCaires/ancolia'],
      ['Excalifont', 'OFL 1.1', 'excalidraw.com'],
    ],
  ],
  [
    'settings.credits.icons',
    [
      ['Kubai Icons', 'MIT', 'icons.kubai.design'],
      ['Simple Icons', 'CC0 1.0', 'simpleicons.org'],
      ['Phosphor Icons', 'MIT', 'github.com/phosphor-icons/core'],
    ],
  ],
  [
    'settings.credits.libraries',
    [
      ['React', 'MIT', 'react.dev'],
      ['shadcn/ui', 'MIT', 'ui.shadcn.com'],
      ['Radix UI', 'MIT', 'radix-ui.com'],
      ['Vaul', 'MIT', 'vaul.emilkowal.ski'],
      ['Tailwind CSS', 'MIT', 'tailwindcss.com'],
      ['Typst', 'Apache 2.0', 'typst.app'],
    ],
  ],
];

const TITLES: Record<Page, string> = { main: 'phone.settings', language: 'settings.language', credits: 'phone.credits' };

export function Settings({
  page,
  mode,
  language,
  used,
  files,
  onPage,
  onBack,
  onMode,
  onLanguage,
}: {
  page: Page;
  mode: Mode;
  /** The language chosen, or `null` when the interface follows the system's. */
  language: string | null;
  used: number;
  files: number;
  onPage: (page: Page) => void;
  onBack: () => void;
  onMode: (mode: Mode) => void;
  onLanguage: (code: string | null) => void;
}) {
  const languages = useMemo(() => languageList(), []);
  const chosen = languages.find((entry) => entry.code === language);
  const shownName = chosen?.name ?? tr('phone.language_system');
  const usedLabel = megabytes(used);
  const room = megabytes(BROWSER_ROOM);
  const forward = <Icon svg={icons.forward} className={styles.sign} />;
  const external = <Icon svg={icons.external} className={styles.sign} />;
  const check = <Icon svg={icons.check} />;

  return (
    <div className={styles.settings}>
      <div className={styles.bar}>
        <Button variant="ghost" className={styles.back} onClick={onBack}>
          <Icon svg={icons.back} size={24} />
          <span>{page === 'main' ? tr('phone.files') : tr('phone.settings')}</span>
        </Button>
      </div>
      <div className={styles.scroll}>
        <h1 className={styles.heading}>{tr(TITLES[page])}</h1>
        {page === 'main' ? (
          <>
            <section className={styles.section}>
              <h2>{tr('settings.page.appearance')}</h2>
              <Card className={styles.theme}>
                <span className={styles.rowLabel}>{tr('phone.theme')}</span>
                <ToggleGroup
                  type="single"
                  value={mode}
                  onValueChange={(next) => next && onMode(next as Mode)}
                  className={styles.segments}
                  aria-label={tr('phone.theme')}
                >
                  {MODES.map((option) => (
                    <ToggleGroupItem key={option.mode} value={option.mode} className={styles.segment}>
                      <Icon svg={option.icon} size={18} />
                      <span>{tr(option.key)}</span>
                    </ToggleGroupItem>
                  ))}
                </ToggleGroup>
              </Card>
              <Card>
                <button className={styles.row} onClick={() => onPage('language')}>
                  <span className={styles.label}>{tr('settings.language')}</span>
                  <span className={styles.value}>{shownName}</span>
                  {forward}
                </button>
              </Card>
            </section>
            <section className={styles.section}>
              <h2>{tr('phone.storage')}</h2>
              <Card>
                <div className={styles.usage}>
                  <div className={styles.line}>
                    <span>{tr('phone.in_this_browser')}</span>
                    <span className={styles.value}>
                      <Values text={tr('phone.storage_used', { used: usedLabel, room })} values={[usedLabel, room]} />
                    </span>
                  </div>
                  <Progress value={Math.min(used / BROWSER_ROOM, 1) * 100} />
                </div>
                <div className={styles.row}>
                  <span className={styles.label}>{tr('phone.files')}</span>
                  <span className={cn(styles.value, styles.mono)}>{files}</span>
                </div>
              </Card>
            </section>
            <section className={styles.section}>
              <h2>{tr('settings.page.about')}</h2>
              <Card>
                <div className={styles.row}>
                  <span className={styles.label}>{tr('phone.version')}</span>
                  <span className={cn(styles.value, styles.mono)}>{version()}</span>
                </div>
                <button className={styles.row} onClick={() => onPage('credits')}>
                  <span className={styles.label}>{tr('phone.credits')}</span>
                  {forward}
                </button>
                <a className={styles.row} href={repository()} target="_blank" rel="noopener">
                  <span className={styles.label}>{tr('phone.source_code')}</span>
                  {external}
                </a>
              </Card>
            </section>
          </>
        ) : page === 'language' ? (
          <section className={styles.section}>
            <Card>
              <button className={styles.row} onClick={() => onLanguage(null)} aria-pressed={language === null}>
                <span className={styles.label}>{tr('phone.language_system')}</span>
                {language === null && check}
              </button>
              {languages.map((entry) => (
                <button key={entry.code} className={styles.row} onClick={() => onLanguage(entry.code)} aria-pressed={language === entry.code}>
                  <span className={styles.label}>{entry.name}</span>
                  {language === entry.code && check}
                </button>
              ))}
            </Card>
          </section>
        ) : (
          CREDITS.map(([title, credits]) => (
            <section key={title} className={styles.section}>
              <h2>{tr(title)}</h2>
              <Card>
                {credits.map(([name, license, link]) => (
                  <a key={name} className={styles.row} href={`https://${link}`} target="_blank" rel="noopener">
                    <span className={styles.label}>{name}</span>
                    <span className={styles.value}>{license}</span>
                    {external}
                  </a>
                ))}
              </Card>
            </section>
          ))
        )}
      </div>
    </div>
  );
}
