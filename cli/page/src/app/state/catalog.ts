// The list of scenarios.

import { Service, computed, inject, signal } from '@angular/core';

import type { Line } from '../core/data';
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

  /** Reads which scenarios there are. */
  async refresh(): Promise<void> {
    try {
      this.all.set(await this.server.scenarios());
    } catch (error) {
      this.notice.complain(error);
    }
  }
}
