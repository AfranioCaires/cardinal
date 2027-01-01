import { useMemo, useReducer, useState, type ReactNode } from 'react';
import { Select as SelectPrimitive } from 'radix-ui';
import { Icon } from '@/components/icon';
import { Dialog, DialogClose, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';
import { languageList, repository, shortcutList, sqlDialects, swatches, themeList, version } from '../core';
import { saveGroupSetting, saveSetting, storedGroup, storedSetting, type Mode } from '../files/store';
import { tr } from '../i18n';
import { CREDITS } from '../settings/Settings';
import { shellIcons } from './icons';
import { Keys } from './TitleBar';

export type SettingsPage =
  | 'appearance'
  | 'accessibility'
  | 'editing'
  | 'presentations'
  | 'files'
  | 'export'
  | 'shortcuts'
  | 'language'
  | 'credits'
  | 'about';

const PAGES: { page: SettingsPage; key: string; icon: string }[] = [
  { page: 'appearance', key: 'settings.page.appearance', icon: shellIcons.palette },
  { page: 'accessibility', key: 'settings.page.accessibility', icon: shellIcons.accessibility },
  { page: 'editing', key: 'settings.page.editing', icon: shellIcons.sliders },
  { page: 'presentations', key: 'settings.page.presentations', icon: shellIcons.presentation },
  { page: 'files', key: 'settings.page.files', icon: shellIcons.folder },
  { page: 'export', key: 'settings.page.export', icon: shellIcons.download },
  { page: 'shortcuts', key: 'settings.page.shortcuts', icon: shellIcons.keyboard },
  { page: 'language', key: 'settings.page.language', icon: shellIcons.globe },
  { page: 'credits', key: 'settings.page.credits', icon: shellIcons.bookOpen },
  { page: 'about', key: 'settings.page.about', icon: shellIcons.info },
];

const MODES: Mode[] = ['light', 'dark', 'system'];

/** The desktop's defaults (crates/cardinal/src/settings.rs) for the groups of `settings.json` these pages change. */
export const ACCESSIBILITY = { color_vision: 'standard', high_contrast: false, motion: 'system', thick_lines: false, focus_ring: false };
export const EXPORT = { png: true, transparent: false, scale: 2, embed: true };
export const PRESENTER = { screen: 'second', camera: 'smooth' };
/** How often unsaved work is kept, in seconds, as the desktop offers it; 20 when nothing is stored. */
export const INTERVALS = [10, 20, 60, 300];
export const AUTOSAVE_SECS = 20;

const BACKGROUNDS = ['dots', 'grid', 'plain'] as const;
const VISIONS = ['standard', 'protanopia', 'deuteranopia', 'tritanopia'];
const MOTIONS: [string, string][] = [
  ['system', 'settings.a11y.motion_follow'],
  ['reduce', 'settings.a11y.motion_always'],
  ['full', 'settings.a11y.motion_never'],
];

/** `key` counted for `n`, in the catalog's `.one` or `.other` form. */
function counted(key: string, n: number): string {
  return tr(`${key}.${n === 1 ? 'one' : 'other'}`, { n });
}

function intervalLabel(secs: number): string {
  return secs < 60 ? counted('settings.every_seconds', secs) : counted('settings.every_minutes', secs / 60);
}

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

/** A label over a control that takes the whole width, such as the swatches or the background cards. */
function Stacked({ label, side, children }: { label: string; side?: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1 border-t border-[var(--hairline)] py-3">
      <div className="flex items-center justify-between">
        <span className="text-[13px] leading-5 font-medium">{label}</span>
        {side && <span className="text-[12.5px] leading-4 text-muted-foreground">{side}</span>}
      </div>
      {children}
    </div>
  );
}

/** The kit's small segmented track: 28 px recessed, the chosen option raised on a strong hairline, 12 px medium. */
const SEGMENTS = 'h-7 w-auto gap-[2px] rounded-[8px] bg-recessed p-[2px]';
const SEGMENT =
  'h-6 flex-none rounded-[6px] px-2 text-[12px] leading-4 font-medium data-[state=on]:bg-[var(--raised)] data-[state=on]:shadow-[inset_0_0_0_1px_var(--hairline-strong)]';

function Choice({ value, options, onChange, label }: { value: string; options: [string, string][]; onChange: (value: string) => void; label: string }) {
  return (
    <ToggleGroup type="single" value={value} onValueChange={(next) => next && onChange(next)} className={SEGMENTS} aria-label={label}>
      {options.map(([id, text]) => (
        <ToggleGroupItem key={id} value={id} className={SEGMENT}>
          {text}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

function Picker({ value, options, onChange, label, width }: { value: string; options: [string, string][]; onChange: (value: string) => void; label: string; width: number }) {
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger className="text-[12.5px]" style={{ width }} aria-label={label}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map(([id, text]) => (
          <SelectItem key={id} value={id}>
            {text}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/** A little sheet in the colours of a theme, for the theme list. */
function ThemeSheet({ sheet, edge, accent }: { sheet: string; edge: string; accent: string }) {
  return (
    <i className="flex size-4 flex-none items-end justify-center rounded-[4px] border pb-[2px]" style={{ background: sheet, borderColor: edge }}>
      <i className="h-[2px] w-2 rounded-full" style={{ background: accent }} />
    </i>
  );
}

/** A sheet with the tool rail down its left side, its tools as dots, with their names beside them when `wide`. */
function RailSheet({ wide }: { wide: boolean }) {
  const shape = 'absolute h-[13px] w-[24px] rounded-[3px] border border-[var(--ink-muted)] bg-[var(--shape-fill)]';
  return (
    <span className="relative block h-[82px] w-[126px] bg-sheet">
      <span className={cn('absolute inset-y-0 left-0 flex flex-col gap-[7px] border-r border-[var(--hairline)] bg-panel pt-2 pl-[7px]', wide ? 'w-[52px]' : 'w-[18px]')}>
        {[0, 1, 2, 3, 4, 5].map((i) => (
          <span key={i} className="flex items-center gap-[5px]">
            <i className={cn('size-[5px] flex-none rounded-full', i === 0 ? 'bg-[var(--accent)]' : 'bg-[var(--hairline-strong)]')} />
            {wide && <i className="h-[3px] w-[30px] rounded-full bg-[var(--hairline-strong)]" />}
          </span>
        ))}
      </span>
      <span className={shape} style={{ left: wide ? 80 : 46, top: 18 }} />
      <span className={shape} style={{ left: wide ? 100 : 80, top: 48 }} />
    </span>
  );
}

/** The sheet's pattern under two shapes, as the desktop's background cards draw it: 168 by 104, 12 px apart. */
function BackgroundSheet({ background }: { background: (typeof BACKGROUNDS)[number] }) {
  const pattern =
    background === 'dots'
      ? { backgroundImage: 'radial-gradient(circle, var(--grid) 1px, transparent 1.5px)', backgroundSize: '12px 12px', backgroundPosition: '6px 6px' }
      : background === 'grid'
        ? {
            backgroundImage: 'linear-gradient(var(--grid) 1px, transparent 1px), linear-gradient(90deg, var(--grid) 1px, transparent 1px)',
            backgroundSize: '12px 12px',
            backgroundPosition: '11.5px 11.5px',
          }
        : {};
  const shape = 'absolute h-[22px] w-[50px] rounded-[4px] border border-[var(--ink-muted)] bg-[var(--shape-fill)]';
  return (
    <span className="relative block h-[104px] w-[168px] bg-sheet" style={pattern}>
      <span className={shape} style={{ left: 22, top: 22 }} />
      <span className={shape} style={{ left: 96, top: 60 }} />
    </span>
  );
}

/** The desktop's settings window, with the pages that apply in a browser; the preferences are kept in `settings.json`. */
export function SettingsDialog({
  open,
  page,
  mode,
  family,
  accent,
  language,
  dark,
  onOpenChange,
  onPage,
  onMode,
  onFamily,
  onAccent,
  onLanguage,
  onChange,
}: {
  open: boolean;
  page: SettingsPage;
  mode: Mode;
  family: string;
  accent: string;
  language: string | null;
  dark: boolean;
  onOpenChange: (open: boolean) => void;
  onPage: (page: SettingsPage) => void;
  onMode: (mode: Mode) => void;
  onFamily: (family: string, mode: Mode) => void;
  onAccent: (accent: string) => void;
  onLanguage: (language: string | null) => void;
  /** Told after any preference of `settings.json` other than the theme and the language changed. */
  onChange?: () => void;
}) {
  const [query, setQuery] = useState('');
  const [keysQuery, setKeysQuery] = useState('');
  const [, changed] = useReducer((count: number) => count + 1, 0);
  const accents = useMemo(() => swatches(family, dark), [family, dark]);
  const chosen = accents.find((swatch) => swatch.id === accent) ?? accents[0];
  const themes = useMemo(() => themeList(), []);
  const languages = useMemo(() => languageList(), []);
  const title = tr(PAGES.find((entry) => entry.page === page)?.key ?? 'settings.title');

  function set(key: string, value: string | number | boolean | undefined) {
    saveSetting(key, value);
    changed();
    onChange?.();
  }

  function setIn(group: string, name: string, value: string | number | boolean) {
    saveGroupSetting(group, name, value);
    changed();
    onChange?.();
  }

  const toggle = (key: string, on: boolean, label: string, invert = false) => (
    <Row label={label}>
      <Switch checked={on} aria-label={label} onCheckedChange={(next) => set(key, (invert ? !next : next) || undefined)} />
    </Row>
  );

  let body: ReactNode;
  if (page === 'appearance') {
    const shownFamily = themes.find((entry) => entry.family === family) ? family : (themes[0]?.family ?? '');
    const current = `${shownFamily}:${dark ? 'dark' : 'light'}`;
    const background = storedSetting('background', 'dots');
    body = (
      <div className="flex flex-col gap-6">
        <Group title={tr('settings.interface')}>
          <Row label={tr('settings.mode')}>
            <Choice value={mode} options={MODES.map((entry) => [entry, tr(`themes.mode.${entry}`)])} onChange={(value) => onMode(value as Mode)} label={tr('settings.mode')} />
          </Row>
          <Row label={tr('settings.family')}>
            <Select
              value={current}
              onValueChange={(value) => {
                const [picked, shade] = value.split(':');
                if (picked) onFamily(picked, shade === 'dark' ? 'dark' : 'light');
              }}
            >
              <SelectTrigger className="w-[220px] text-[12.5px]" aria-label={tr('settings.family')}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent className="min-w-[220px]">
                {[false, true].map((shade) => (
                  <SelectPrimitive.Group key={String(shade)}>
                    <SelectPrimitive.Label className="px-2 pt-1.5 pb-1 text-[11.5px] leading-4 font-medium text-muted-foreground">
                      {tr(shade ? 'settings.themes_dark' : 'settings.themes_light')}
                    </SelectPrimitive.Label>
                    {themes
                      .filter((entry) => entry.dark === shade)
                      .map((entry) => (
                        <SelectItem
                          key={`${entry.family}:${shade}`}
                          value={`${entry.family}:${shade ? 'dark' : 'light'}`}
                          indicator={<Icon svg={shellIcons.check} size={14} />}
                        >
                          <span className="flex items-center gap-2">
                            <ThemeSheet {...entry} />
                            {entry.name}
                          </span>
                        </SelectItem>
                      ))}
                  </SelectPrimitive.Group>
                ))}
              </SelectContent>
            </Select>
          </Row>
          <Stacked label={tr('settings.accent')} side={chosen?.label}>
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
          </Stacked>
        </Group>
        <Group title={tr('settings.canvas')}>
          <Stacked label={tr('settings.background')}>
            <div className="flex gap-4" role="radiogroup" aria-label={tr('settings.background')}>
              {BACKGROUNDS.map((entry) => {
                const on = entry === background;
                return (
                  <button key={entry} role="radio" aria-checked={on} className="group flex flex-col items-center gap-3" onClick={() => set('background', entry)}>
                    <span
                      className={cn(
                        'overflow-hidden rounded-[7px] border transition-colors duration-[120ms]',
                        on ? 'border-foreground' : 'border-[var(--hairline-strong)] group-hover:border-[var(--border-hover)]',
                      )}
                    >
                      <BackgroundSheet background={entry} />
                    </span>
                    <span className={cn('text-[12.5px] leading-4', on ? 'text-foreground' : 'text-muted-foreground')}>{tr(`files.bg.${entry}`)}</span>
                  </button>
                );
              })}
            </div>
          </Stacked>
        </Group>
      </div>
    );
  } else if (page === 'accessibility') {
    const access = storedGroup('accessibility', ACCESSIBILITY);
    const flag = (name: keyof typeof ACCESSIBILITY, label: string) => (
      <Row label={label}>
        <Switch checked={Boolean(access[name])} aria-label={label} onCheckedChange={(next) => setIn('accessibility', name, next)} />
      </Row>
    );
    body = (
      <div className="flex flex-col gap-6">
        <Group title={tr('settings.a11y.group_colors')}>
          <Row label={tr('settings.a11y.vision')}>
            <Choice
              value={access.color_vision}
              options={VISIONS.map((entry) => [entry, tr(`settings.a11y.vision_${entry}`)])}
              onChange={(value) => setIn('accessibility', 'color_vision', value)}
              label={tr('settings.a11y.vision')}
            />
          </Row>
          {flag('high_contrast', tr('settings.a11y.contrast'))}
        </Group>
        <Group title={tr('settings.a11y.group_motion')}>
          <Row label={tr('settings.a11y.motion')}>
            <Choice value={access.motion} options={MOTIONS.map(([id, key]) => [id, tr(key)])} onChange={(value) => setIn('accessibility', 'motion', value)} label={tr('settings.a11y.motion')} />
          </Row>
        </Group>
        <Group title={tr('settings.a11y.group_size')}>
          {flag('thick_lines', tr('settings.a11y.thick_lines'))}
          {flag('focus_ring', tr('settings.a11y.focus_ring'))}
        </Group>
      </div>
    );
  } else if (page === 'editing') {
    const author = storedSetting('author', '');
    body = (
      <div className="flex flex-col gap-6">
        <Group title={tr('settings.canvas')}>
          {toggle('snap_off', !storedSetting('snap_off', false), tr('settings.snap'), true)}
          {toggle('hide_minimap', !storedSetting('hide_minimap', false), tr('settings.minimap'), true)}
          {toggle('hide_pins', !storedSetting('hide_pins', false), tr('settings.pins'), true)}
          {toggle('floating_tools', storedSetting('floating_tools', false), tr('settings.floating_tools'))}
          <Row label={tr('settings.rail')}>
            <span className="flex gap-4 py-2" role="radiogroup" aria-label={tr('settings.rail')}>
              {(['compact', 'wide'] as const).map((entry) => {
                const on = storedSetting('tool_rail', 'compact') === entry;
                return (
                  <button key={entry} role="radio" aria-checked={on} className="group flex flex-col items-center gap-3" onClick={() => set('tool_rail', entry)}>
                    <span
                      className={cn(
                        'overflow-hidden rounded-[7px] border transition-colors duration-[120ms]',
                        on ? 'border-foreground' : 'border-[var(--hairline-strong)] group-hover:border-[var(--border-hover)]',
                      )}
                    >
                      <RailSheet wide={entry === 'wide'} />
                    </span>
                    <span className={cn('text-[12.5px] leading-4', on ? 'font-medium text-foreground' : 'text-muted-foreground')}>{tr(`files.rail.${entry}`)}</span>
                  </button>
                );
              })}
            </span>
          </Row>
        </Group>
        <Group title={tr('settings.diagnostics')}>{toggle('frame_meter', storedSetting('frame_meter', false), tr('settings.frame_meter'))}</Group>
        <Group title={tr('settings.authoring')}>
          <Row label={tr('settings.author')}>
            <input
              defaultValue={author}
              placeholder={tr('settings.author')}
              aria-label={tr('settings.author')}
              onChange={(event) => set('author', event.currentTarget.value.trim() || undefined)}
              className="h-7 w-[220px] rounded-md border border-input bg-background px-2 text-[13px] outline-none transition-colors duration-[120ms] hover:border-[var(--border-hover)] focus-visible:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]"
            />
          </Row>
        </Group>
      </div>
    );
  } else if (page === 'presentations') {
    const presenter = storedGroup('presenter', PRESENTER);
    body = (
      <Group title={tr('settings.presenter.title')}>
        <Row label={tr('settings.presenter.open_on')}>
          <Picker
            width={160}
            value={presenter.screen}
            options={[
              ['second', tr('settings.presenter.second_screen')],
              ['same', tr('settings.presenter.same_screen')],
            ]}
            onChange={(value) => setIn('presenter', 'screen', value)}
            label={tr('settings.presenter.open_on')}
          />
        </Row>
        <Row label={tr('settings.presenter.camera')}>
          <Choice
            value={presenter.camera}
            options={[
              ['smooth', tr('settings.presenter.smooth')],
              ['cut', tr('slides.transition.cut')],
            ]}
            onChange={(value) => setIn('presenter', 'camera', value)}
            label={tr('settings.presenter.camera')}
          />
        </Row>
      </Group>
    );
  } else if (page === 'files') {
    const autosave = !storedSetting('autosave_off', false);
    const every = storedSetting('autosave_secs', AUTOSAVE_SECS);
    const dialects = sqlDialects();
    const dialect = storedSetting('sql_dialect', dialects[0]?.id ?? '');
    body = (
      <div className="flex flex-col">
        <div className="mt-4 mb-1 flex h-9 items-center gap-2 rounded-md bg-panel px-3 text-[12.5px] leading-4 text-muted-foreground">
          <Icon svg={shellIcons.info} size={16} />
          {tr('settings.web_save')}
        </div>
        <div className="flex flex-col gap-6">
          <Group title={tr('settings.recovery')}>
            {toggle('autosave_off', autosave, tr('settings.autosave'), true)}
            {autosave && (
              <Row label={tr('settings.autosave_every')}>
                <Picker
                  width={150}
                  value={String(INTERVALS.includes(every) ? every : AUTOSAVE_SECS)}
                  options={INTERVALS.map((secs) => [String(secs), intervalLabel(secs)])}
                  onChange={(value) => set('autosave_secs', Number(value))}
                  label={tr('settings.autosave_every')}
                />
              </Row>
            )}
          </Group>
          <Group title={tr('settings.new_projects')}>
            <Row label={tr('settings.sql_dialect')}>
              <Picker width={170} value={dialect} options={dialects.map((entry) => [entry.id, entry.label])} onChange={(value) => set('sql_dialect', value)} label={tr('settings.sql_dialect')} />
            </Row>
          </Group>
        </div>
      </div>
    );
  } else if (page === 'export') {
    const prefs = storedGroup('export', EXPORT);
    body = (
      <div className="flex flex-col gap-6">
        <Group title={tr('settings.export.image')}>
          <Row label={tr('settings.export.format')}>
            <Choice
              value={prefs.png ? 'png' : 'svg'}
              options={[
                ['png', 'PNG'],
                ['svg', 'SVG'],
              ]}
              onChange={(value) => setIn('export', 'png', value === 'png')}
              label={tr('settings.export.format')}
            />
          </Row>
          <Row label={tr('settings.export.transparent')}>
            <Switch checked={prefs.transparent} aria-label={tr('settings.export.transparent')} onCheckedChange={(next) => setIn('export', 'transparent', next)} />
          </Row>
          <Row label={tr('settings.export.scale')}>
            <Choice
              value={String(prefs.scale)}
              options={[1, 2, 3].map((scale) => [String(scale), `${scale}×`])}
              onChange={(value) => setIn('export', 'scale', Number(value))}
              label={tr('settings.export.scale')}
            />
          </Row>
        </Group>
        <Group title={tr('settings.export.file')}>
          <Row label={tr('settings.export.embed')}>
            <Switch checked={prefs.embed} aria-label={tr('settings.export.embed')} onCheckedChange={(next) => setIn('export', 'embed', next)} />
          </Row>
        </Group>
      </div>
    );
  } else if (page === 'shortcuts') {
    const areas = shortcutList(keysQuery);
    body = (
      <div className="flex flex-col gap-6">
        {areas.map((area) => (
          <section key={area.label} className="flex flex-col">
            <h3 className="pb-1 text-[13px] leading-5 font-semibold">{area.label}</h3>
            {area.entries.map(([name, keys]) => (
              <div key={`${name}:${keys}`} className="flex h-[34px] items-center justify-between border-t border-[var(--hairline)] text-[13px]">
                <span>{name}</span>
                <Keys keys={keys.split(' ')} boxed />
              </div>
            ))}
          </section>
        ))}
        {areas.length === 0 && <p className="py-8 text-center text-[13px] text-muted-foreground">{tr('settings.keys.none', { query: keysQuery.trim() })}</p>}
      </div>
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
          {page === 'shortcuts' && (
            <div className="flex-none px-5 pb-3">
              <label className="flex h-7 items-center gap-2 rounded-md px-2 text-muted-foreground shadow-[inset_0_0_0_1px_var(--hairline-strong)] focus-within:shadow-[0_0_0_1px_var(--accent),0_0_0_3px_var(--accent-wash)]">
                <Icon svg={shellIcons.search} size={14} />
                <input
                  value={keysQuery}
                  onChange={(event) => setKeysQuery(event.currentTarget.value)}
                  placeholder={tr('settings.keys.search')}
                  className="h-full min-w-0 flex-1 bg-transparent text-[13px] text-foreground outline-none placeholder:text-muted-foreground"
                />
              </label>
            </div>
          )}
          <div className="min-h-0 flex-1 overflow-y-auto px-5 pb-4 [scrollbar-width:thin]">{body}</div>
          {page === 'shortcuts' && (
            <footer className="flex h-14 flex-none items-center gap-2 border-t border-[var(--hairline)] px-5 text-[12.5px] leading-4 text-muted-foreground">
              <Icon svg={shellIcons.lock} size={16} />
              {tr('settings.keys.read_only')}
            </footer>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
