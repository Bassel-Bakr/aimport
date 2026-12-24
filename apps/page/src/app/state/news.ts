// Whether there is something new.

import { Service, signal } from '@angular/core';

import { RELEASES } from '../core/pages.gen';

const KEY = 'version';
const NEWEST = RELEASES[0].version;

/** Knows whether somebody has looked at what the newest version changed. */
@Service()
export class News {
  /** Whether the page was updated and nobody has looked yet. */
  readonly isUnseen = signal(false);

  /** Compares the version with that of last time. For a new visitor, nothing is new. */
  constructor() {
    const last = localStorage.getItem(KEY);
    if (last === null) this.see();
    else this.isUnseen.set(last !== NEWEST);
  }

  /** Remembers that somebody has looked. */
  see(): void {
    localStorage.setItem(KEY, NEWEST);
    this.isUnseen.set(false);
  }
}
