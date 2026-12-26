// The list of scenarios.

import { Service, computed, inject, signal } from '@angular/core';

import type { Line } from '../core/data';
import { difference } from '../core/lists';
import { Notice } from './notice';
import { Server } from './server';

/** Knows which scenarios there are, and which of them somebody looks for. */
@Service()
export class Catalog {
  /** What answers. */
  private readonly server = inject(Server);
  /** What says that something went wrong. */
  private readonly notice = inject(Notice);
  /** All scenarios. */
  readonly all = signal<Line[]>([]);
  /** The names of the games. */
  readonly games = computed(() => [...new Set(this.all().map(({ game }) => game))]);
  /** The game whose scenarios are shown, or nothing for all. */
  readonly game = signal<string | null>(null);
  /** Whether the folders are being read again. */
  readonly isReading = signal(false);
  /** What somebody typed. */
  readonly search = signal('');
  /** The scenarios that match. */
  readonly found = computed(() => {
    const words = this.search().toLowerCase().split(/\s+/);
    const game = this.game();
    return this.all().filter(
      (line) =>
        (!game || line.game === game) &&
        words.every((word) => line.name.toLowerCase().includes(word)),
    );
  });

  /** Opens files, and returns the last scenario among them. */
  async open(files: Iterable<File>): Promise<Line | null> {
    const names = new Set<string>();
    for (const file of files) {
      try {
        // Each file needs the converter, which does one thing after the other.
        // oxlint-disable-next-line no-await-in-loop
        this.all.set(await this.server.open(file));
        names.add(file.name.replace(/\.[^.]*$/u, '').toLowerCase());
      } catch (error) {
        this.notice.complain(error);
      }
    }
    return this.all().findLast((line) => names.has(line.name.toLowerCase())) ?? null;
  }

  /** Has the program look into the folders again, and says what is new there. */
  async reread(): Promise<void> {
    if (this.isReading()) return;
    this.isReading.set(true);
    try {
      const old = new Set(this.all().map(({ id }) => id));
      const all = await this.server.reread();
      this.all.set(all);
      this.notice.say(difference(old, new Set(all.map(({ id }) => id))));
    } catch (error) {
      this.notice.complain(error);
    }
    this.isReading.set(false);
  }

  /** Reads which scenarios there are. */
  async refresh(): Promise<void> {
    try {
      this.all.set(await this.server.scenarios());
    } catch (error) {
      this.notice.complain(error);
    }
  }
}
