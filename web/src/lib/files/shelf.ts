import { useSyncExternalStore } from 'react';
import { blank, freeName, renamed, summarize, type Summary } from '../core';
import { tr } from '../i18n';
import { largestId, loadFiles, removeFile, saveFile } from './store';

/** A stored file as the list shows it. One that cannot be read is left out, and its entry kept. */
export interface File extends Summary {
  id: number;
  text: string;
  /** When it last changed, in Unix seconds, or 0 when that is not known. */
  edited: number;
}

/** Why the last change could not be kept, as the notice over the list says it. */
export interface Failure {
  title: string;
  detail: string;
}

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** The files kept in this browser, read again after every change so another tab's changes show too. */
export class Shelf {
  files: File[] = [];
  used = 0;
  loading = true;
  private shownFailure: Failure | null = null;
  private nextId = 0;
  private listeners = new Set<() => void>();
  /** Counts the changes, so a screen that reads the shelf draws again after each. */
  private version = 0;

  /** Why the last change could not be kept, or `null`. */
  get failure(): Failure | null {
    return this.shownFailure;
  }

  set failure(failure: Failure | null) {
    this.shownFailure = failure;
    this.changed();
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  snapshot = () => this.version;

  private changed() {
    this.version++;
    for (const listener of this.listeners) listener();
  }

  /** Reads the stored files again. Call once the core has loaded. */
  reload() {
    const { files, used } = loadFiles();
    const read: File[] = [];
    for (const file of files) {
      try {
        read.push({ ...file, ...summarize(file.text) });
      } catch (error) {
        console.error(`phone/${file.id}.cardinal`, error);
      }
    }
    this.files = read;
    this.used = used;
    this.loading = false;
    this.changed();
  }

  find(id: number): File | undefined {
    return this.files.find((file) => file.id === id);
  }

  /** A number no stored file has, even one another tab stored after this one loaded. */
  private newId(): number {
    this.nextId = Math.max(this.nextId, largestId()) + 1;
    return this.nextId;
  }

  /** `name`, or `name` with the first number no stored file has after it. */
  freeName(name: string): string {
    return freeName(
      name,
      this.files.map((file) => file.title),
    );
  }

  /** Stores `text` as file `id`, or says why it could not; `true` when it is stored. */
  private store(id: number, text: string): boolean {
    try {
      saveFile(id, text);
      return true;
    } catch (error) {
      this.shownFailure = { title: tr('phone.save_failed'), detail: message(error) };
      return false;
    }
  }

  /** Starts a file of `kind` (a diagram kind, `paper` or `presentation`) named `name` and returns its id. */
  create(kind: string, name: string): number | null {
    let text: string;
    try {
      text = blank(kind, this.freeName(name));
    } catch (error) {
      this.shownFailure = { title: tr('phone.save_failed'), detail: message(error) };
      this.changed();
      return null;
    }
    const id = this.newId();
    this.shownFailure = null;
    this.store(id, text);
    this.reload();
    return this.find(id) ? id : null;
  }

  /** Gives file `id` the name `name`, unless it is blank. */
  rename(id: number, name: string) {
    const file = this.find(id);
    const trimmed = name.trim();
    if (!file || !trimmed) return;
    try {
      this.store(id, renamed(file.text, trimmed));
    } catch (error) {
      this.shownFailure = { title: tr('phone.save_failed'), detail: message(error) };
    }
    this.reload();
  }

  /** Stores a copy of file `id` under a new number, named as a copy, and puts it first. */
  duplicate(id: number) {
    const file = this.find(id);
    if (!file) return;
    try {
      const name = this.freeName(tr('phone.copy_of', { name: file.title }));
      this.store(this.newId(), renamed(file.text, name));
    } catch (error) {
      this.shownFailure = { title: tr('phone.save_failed'), detail: message(error) };
    }
    this.reload();
  }

  /** Keeps the `.cardinal` bytes `bytes` as file `id`, as the board gives them back after editing. */
  save(id: number, bytes: Uint8Array) {
    this.shownFailure = null;
    this.store(id, new TextDecoder().decode(bytes));
    this.reload();
  }

  remove(id: number) {
    try {
      removeFile(id);
    } catch (error) {
      this.shownFailure = { title: tr('phone.delete_failed'), detail: message(error) };
    }
    this.reload();
  }

  /**
   * Keeps the `.cardinal` file `name` picked on the device and returns its id: the stored one when the same file is
   * already kept, or a new one under a name no other file has.
   */
  adopt(name: string, bytes: Uint8Array): number | null {
    let text: string;
    let title: string;
    try {
      text = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
      title = summarize(text).title;
    } catch (error) {
      console.error(error);
      this.shownFailure = { title: tr('phone.open_failed_name', { name }), detail: tr('phone.open_unreadable') };
      this.changed();
      return null;
    }
    return this.keep(text, title);
  }

  /** Keeps the `.cardinal` text `text`, called `title`, and returns its id, as [`adopt`] does for a picked file. */
  keep(text: string, title: string = summarize(text).title): number | null {
    const same = this.files.find((file) => file.text === text);
    if (same) return same.id;
    const free = this.freeName(title);
    if (free !== title) text = renamed(text, free);
    const id = this.newId();
    this.shownFailure = null;
    this.store(id, text);
    this.reload();
    return this.find(id) ? id : null;
  }
}

/** Draws the calling component again whenever `shelf` changes. */
export function useShelf(shelf: Shelf): Shelf {
  useSyncExternalStore(shelf.subscribe, shelf.snapshot);
  return shelf;
}
