import { useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { Icon } from '@/components/icon';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Progress } from '@/components/ui/progress';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';
import { fold } from '../core';
import { useShelf, type Shelf } from '../files/shelf';
import { BROWSER_ROOM } from '../files/store';
import { fileKind, tr } from '../i18n';
import { FileSign } from './FileSign';
import styles from './Home.module.css';
import * as icons from './icons';
import { ManageSheet } from './ManageSheet';
import { NewSheet } from './NewSheet';
import { Picture } from './Picture';
import { editedLabel, megabytes } from './time';
import { Values } from './Values';

/** The share of the browser's room from which the list warns that it is running out. */
const NEARLY_FULL = 0.9;
/** The widths of the name and of the line under it in the rows shown while the files are read. */
const LOADING: [number, number][] = [
  [210, 145],
  [170, 125],
  [240, 160],
  [150, 115],
  [200, 140],
  [180, 130],
  [220, 150],
];
/** How long a finger rests on a row before its actions open. */
const HOLD_MS = 500;
/** A finger that moves further than this, in pixels, is scrolling, not holding. */
const HOLD_SLOP = 10;

/** The empty screen's illustration in the theme, as the GPUI app recolours the book's drawing. */
function drawing(dark: boolean): string {
  const colors: [string, string][] = dark
    ? [
        ['#0A0A0A', '#EDEDED'],
        ['#FFFFFF', '#161616'],
        ['#F6F6F6', '#1A1A1A'],
        ['#ECECEC', '#222222'],
        ['#F4F4F4', '#1C1C1C'],
        ['#EAEAEA', '#242424'],
        ['#DEDEDE', '#2A2A2A'],
        ['#E6E6E6', '#262626'],
        ['#C8C8C8', '#3A3A3A'],
        ['#B5B5B5', '#555555'],
        ['#4D41D2', '#FF5C72'],
        ['#3A2FB4', '#D9485E'],
        ['#6E64E6', '#FF8A99'],
      ]
    : [
        ['#4D41D2', '#C41E3A'],
        ['#3A2FB4', '#A81832'],
        ['#6E64E6', '#D94A62'],
      ];
  const svg = colors.reduce((text, [from, to]) => text.replaceAll(from, to), icons.emptyDrawing);
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

export function Home({
  shelf,
  dark,
  onOpen,
  onSettings,
  onPick,
}: {
  shelf: Shelf;
  dark: boolean;
  onOpen: (id: number) => void;
  onSettings: () => void;
  onPick: () => void;
}) {
  useShelf(shelf);
  const [query, setQuery] = useState('');
  const [byName, setByName] = useState(false);
  const [creating, setCreating] = useState(false);
  const [managing, setManaging] = useState<number | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const hold = useRef<{ timer: number; x: number; y: number } | null>(null);
  const held = useRef(false);

  // The core folds text only once it has loaded, which the shelf waits for.
  const words = shelf.loading ? [] : fold(query).split(/\s+/).filter(Boolean);
  const found = shelf.files.filter((file) => {
    const row = fold(`${file.title} ${fileKind(file.kind)}`);
    return words.every((word) => row.includes(word));
  });
  const shown = byName ? [...found].sort((a, b) => (fold(a.title) < fold(b.title) ? -1 : fold(a.title) > fold(b.title) ? 1 : 0)) : found;
  const count = String(shelf.files.length);
  const share = shelf.used / BROWSER_ROOM;
  const used = megabytes(shelf.used);
  const room = megabytes(BROWSER_ROOM);
  const emptyDrawing = useMemo(() => drawing(dark), [dark]);

  function cancelHold() {
    if (hold.current) window.clearTimeout(hold.current.timer);
    hold.current = null;
  }

  function startHold(event: ReactPointerEvent, id: number) {
    if (event.pointerType === 'mouse') return;
    held.current = false;
    cancelHold();
    hold.current = {
      x: event.clientX,
      y: event.clientY,
      timer: window.setTimeout(() => {
        held.current = true;
        hold.current = null;
        setManaging(id);
      }, HOLD_MS),
    };
  }

  function moveHold(event: ReactPointerEvent) {
    const at = hold.current;
    if (at && Math.hypot(event.clientX - at.x, event.clientY - at.y) > HOLD_SLOP) cancelHold();
  }

  function openRow(id: number) {
    if (held.current) {
      held.current = false;
      return;
    }
    onOpen(id);
  }

  function created(id: number | null) {
    setCreating(false);
    if (id !== null) onOpen(id);
  }

  /** Letting go of the search field, and so of the keyboard, when the list is touched. */
  function leaveSearch() {
    if (field.current && document.activeElement === field.current) field.current.blur();
  }

  const listed = shelf.loading || shelf.files.length > 0;

  return (
    <div className={cn(styles.home, 'md:mx-auto md:w-full md:max-w-[640px]')}>
      <header className={styles.brand}>
        <Icon svg={dark ? icons.markDark : icons.markLight} size={24} />
        <span className={styles.word}>cardinal</span>
        <Button variant="ghost" size="icon" aria-label={tr('phone.settings')} title={tr('phone.settings')} disabled={shelf.loading} onClick={onSettings}>
          <Icon svg={icons.settings} size={22} />
        </Button>
      </header>

      <div className={styles.title}>
        <h1 className={styles.heading}>{tr('phone.files')}</h1>
        <p className={styles.count}>
          {shelf.loading ? (
            <Skeleton style={{ width: 120, height: 10 }} />
          ) : !shelf.files.length ? (
            tr('phone.in_this_browser')
          ) : (
            <Values text={tr('phone.in_this_browser_count', { count })} values={[count]} />
          )}
        </p>
      </div>

      {listed && (
        <div className={styles.tools}>
          <label className={styles.search}>
            <Icon svg={icons.search} />
            <Input
              ref={field}
              className={styles.field}
              value={query}
              onChange={(event) => setQuery(event.currentTarget.value)}
              type="search"
              enterKeyHint="search"
              autoComplete="off"
              placeholder={tr('phone.search')}
              aria-label={tr('phone.search')}
              onKeyDown={(event) => {
                if (event.key === 'Enter') field.current?.blur();
              }}
            />
            {query && (
              <Button variant="ghost" size="icon" className={styles.clear} aria-label={tr('phone.search_clear')} title={tr('phone.search_clear')} onClick={() => setQuery('')}>
                <Icon svg={icons.close} />
              </Button>
            )}
          </label>
          <Button variant="secondary" className={styles.sort} aria-label={byName ? tr('phone.sort_name') : tr('phone.sort_recent')} onClick={() => setByName(!byName)}>
            <Icon svg={icons.sort} />
            <span>{byName ? tr('phone.sort_name') : tr('phone.sort_recent')}</span>
          </Button>
        </div>
      )}

      {shelf.failure && (
        <Alert className={styles.notice}>
          <div className={styles.noticeWords}>
            <AlertTitle>{shelf.failure.title}</AlertTitle>
            <AlertDescription>{shelf.failure.detail}</AlertDescription>
          </div>
          <Button variant="ghost" size="icon" className={styles.noticeClose} aria-label={tr('phone.close')} title={tr('phone.close')} onClick={() => (shelf.failure = null)}>
            <Icon svg={icons.close} />
          </Button>
        </Alert>
      )}

      <div className={styles.body} onPointerDown={leaveSearch} onScroll={leaveSearch} role="presentation">
        {shelf.loading ? (
          <div className={styles.rows} aria-hidden="true">
            {LOADING.map(([name, line], i) => (
              <div key={i} className={cn(styles.row, i > 0 && styles.lined)}>
                <span className={cn(styles.thumb, styles.placeholder)} />
                <span className={styles.bones}>
                  <Skeleton style={{ width: name, height: 12 }} />
                  <Skeleton style={{ width: line, height: 10 }} />
                </span>
              </div>
            ))}
          </div>
        ) : !shelf.files.length ? (
          <div className={styles.empty}>
            <img src={emptyDrawing} width={240} height={180} alt="" />
            <h2>{tr('phone.empty_title')}</h2>
            <p>{tr('phone.empty_detail')}</p>
          </div>
        ) : !shown.length ? (
          <p className={styles.none}>{tr('phone.no_results')}</p>
        ) : (
          <div className={styles.rows}>
            {share >= NEARLY_FULL && (
              <Alert variant="warning" role="status" className={styles.notice}>
                <Icon svg={icons.alert} data-slot="alert-icon" className={styles.warningGlyph} />
                <div className={styles.noticeWords}>
                  <AlertTitle>{tr('phone.storage_low_title')}</AlertTitle>
                  <AlertDescription>
                    <Values text={tr('phone.storage_low', { used, room })} values={[used, room]} />
                  </AlertDescription>
                  <Progress value={Math.min(share, 1) * 100} className={styles.meter} indicator={styles.meterFill} />
                </div>
              </Alert>
            )}
            {shown.map((file, i) => {
              const edited = editedLabel(file.edited);
              return (
                <div key={file.id} className={cn(styles.row, i > 0 && styles.lined)}>
                  <button
                    className={styles.open}
                    aria-label={file.title}
                    onClick={() => openRow(file.id)}
                    onPointerDown={(event) => startHold(event, file.id)}
                    onPointerMove={moveHold}
                    onPointerUp={cancelHold}
                    onPointerCancel={cancelHold}
                    onContextMenu={(event) => event.preventDefault()}
                  >
                    <span className={styles.thumb}>
                      {file.kind === 'paper' || file.kind === 'presentation' ? (
                        <FileSign kind={file.kind} width={48} />
                      ) : (
                        <Picture text={file.text} dark={dark} width={56} height={56} margin={4} />
                      )}
                    </span>
                    <span className={styles.words}>
                      <span className={styles.name}>{file.title}</span>
                      <span className={styles.detail}>{edited ? `${fileKind(file.kind)} · ${edited}` : fileKind(file.kind)}</span>
                    </span>
                  </button>
                  <Button variant="ghost" size="icon" className={styles.more} aria-label={tr('phone.more')} title={tr('phone.more')} onClick={() => setManaging(file.id)}>
                    <Icon svg={icons.more} />
                  </Button>
                </div>
              );
            })}
            <div className={styles.after} />
          </div>
        )}
        {listed && <div className={styles.fade} aria-hidden="true" />}
      </div>

      <div className={styles.actions}>
        <Button variant="secondary" disabled={shelf.loading} onClick={onPick}>
          <Icon svg={icons.upload} />
          <span>{tr('phone.open_file')}</span>
        </Button>
        <Button disabled={shelf.loading} onClick={() => setCreating(true)}>
          <Icon svg={icons.plus} />
          <span>{tr('phone.new')}</span>
        </Button>
      </div>

      {creating && <NewSheet shelf={shelf} dark={dark} onClose={() => setCreating(false)} onCreated={created} />}
      {managing !== null && <ManageSheet shelf={shelf} id={managing} onClose={() => setManaging(null)} />}
    </div>
  );
}
