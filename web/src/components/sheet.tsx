import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import { Drawer, DrawerContent, DrawerTitle } from '@/components/ui/drawer';
import { Icon } from '@/components/icon';
import * as icons from '@/lib/home/icons';
import { tr } from '@/lib/i18n';
import { cn } from '@/lib/utils';

// The app's one sheet, on shadcn's drawer (Vaul), as the GPUI phone app's sheets (crates/cardinal/src/phone/sheet.rs):
// it rises on Vaul's curve, a finger pulls it from anywhere on it, a fling or a long pull closes it, and its content
// scrolls first when it can.

const SheetContext = createContext<{ close: () => void }>({ close: () => {} });

/** Lowers the sheet the caller is in, then tells its owner it is gone. */
export function useSheet() {
  return useContext(SheetContext);
}

export function Sheet({
  title,
  kind = null,
  rests,
  open: wanted = true,
  onBack,
  onClose,
  scaleBackground = false,
  className,
  children,
}: {
  title: string;
  /** What the sheet is about, after its title. */
  kind?: string | null;
  /** The heights the sheet rests at in pixels, lowest first; none for one rest at the height of its content. */
  rests?: number[];
  /** Set to `false` to lower the sheet from outside it. */
  open?: boolean;
  /** Shows a back button before the title. */
  onBack?: () => void;
  /** Called once the sheet is down, after a tap outside it, on its close button or a pull down. */
  onClose: () => void;
  /** The page behind shrinks back while the sheet is up, as Vaul's `shouldScaleBackground`. */
  scaleBackground?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(true);
  const points = rests && rests.length > 1 ? rests.map((rest) => `${rest}px`) : undefined;
  const [snap, setSnap] = useState<number | string | null>(points?.[0] ?? null);
  const lower = !!points && snap === points[0];
  const close = () => setOpen(false);

  useEffect(() => {
    if (!wanted) setOpen(false);
  }, [wanted]);

  const closed = useRef(onClose);
  closed.current = onClose;
  // Vaul reports the end of its animation only for closes it starts itself (a pull, a tap outside), so the owner hears
  // of every close here, once the 500 ms of Vaul's motion are over.
  useEffect(() => {
    if (open) return;
    const timer = window.setTimeout(() => closed.current(), 500);
    return () => window.clearTimeout(timer);
  }, [open]);

  /** The grip toggles the two heights. */
  const toggle = () => {
    if (points) setSnap(lower ? (points[points.length - 1] ?? null) : (points[0] ?? null));
  };

  const drawer = {
    open,
    onOpenChange: setOpen,
    shouldScaleBackground: scaleBackground,
    setBackgroundColorOnScale: false,
    // A sheet of two heights leaves the page under its lower height to the finger; the scrim comes at the taller.
    modal: !points,
  };
  const content = (
    <>
      {points && (
        <div
          className={cn(
            'fixed inset-0 z-50 bg-[rgb(0_0_0/var(--scrim))] transition-opacity duration-500 ease-[cubic-bezier(0.32,0.72,0,1)]',
            lower || !open ? 'pointer-events-none opacity-0' : 'opacity-100',
          )}
          onPointerDown={close}
        />
      )}
      <DrawerContent className={cn(points && 'h-dvh max-h-none', className)} aria-describedby={undefined}>
        <button
          className="relative z-[1] -mb-[13px] grid h-6 w-24 shrink-0 cursor-pointer content-start justify-items-center self-center pt-1.5"
          aria-label={tr('phone.props_height')}
          onClick={toggle}
        >
          <span className="block h-[5px] w-9 rounded-[3px] bg-[var(--grab)]" />
        </button>
        <header className={cn('flex h-[52px] shrink-0 items-center pr-1', onBack ? 'pl-1' : 'pl-4')}>
          {onBack && (
            <Button variant="ghost" size="icon" aria-label={tr('phone.back')} title={tr('phone.back')} onClick={onBack}>
              <Icon svg={icons.back} size={20} />
            </Button>
          )}
          <DrawerTitle className="m-0 min-w-0 flex-1 truncate text-[17px] leading-[22px] font-semibold">
            {title}
            {kind && <small className="ml-1 text-[13px] leading-[18px] font-normal text-muted-foreground">· {kind}</small>}
          </DrawerTitle>
          <Button variant="ghost" size="icon" className="text-muted-foreground" aria-label={tr('phone.close')} title={tr('phone.close')} onClick={close}>
            <Icon svg={icons.close} size={22} />
          </Button>
        </header>
        <div className="min-h-0 flex-1 overflow-y-auto [scrollbar-width:none]">{children}</div>
      </DrawerContent>
    </>
  );

  return (
    <SheetContext.Provider value={{ close }}>
      {points ? (
        <Drawer {...drawer} snapPoints={points} activeSnapPoint={snap} setActiveSnapPoint={setSnap} fadeFromIndex={points.length - 1}>
          {content}
        </Drawer>
      ) : (
        <Drawer {...drawer}>{content}</Drawer>
      )}
    </SheetContext.Provider>
  );
}
