import type * as React from 'react';

/** The trigger of the popup open now when the pointer opened it. */
let pointerTrigger: HTMLElement | null = null;

/**
 * Handlers for a popup's trigger that note whether the pointer or a key opened it, so that closing it can give the
 * trigger back its focus without a ring, as the desktop shows none until a key moves the focus.
 */
export function noteOpener<T extends HTMLElement>(props: { onPointerDown?: React.PointerEventHandler<T>; onKeyDown?: React.KeyboardEventHandler<T> }) {
  return {
    onPointerDown: (event: React.PointerEvent<T>) => {
      pointerTrigger = event.currentTarget;
      props.onPointerDown?.(event);
    },
    onKeyDown: (event: React.KeyboardEvent<T>) => {
      pointerTrigger = null;
      props.onKeyDown?.(event);
    },
  };
}

/** A popup's `onCloseAutoFocus`: a trigger the pointer used takes the focus back with no ring; a key's keeps it. */
export function closeFocus(event: Event) {
  const trigger = pointerTrigger;
  pointerTrigger = null;
  if (!trigger?.isConnected) return;
  event.preventDefault();
  // `focusVisible` is a newer FocusOptions member that TypeScript's DOM types do not list yet.
  trigger.focus({ preventScroll: true, focusVisible: false } as FocusOptions);
}
