// The list of scenarios.

import { DecimalPipe } from '@angular/common';
import { Component, computed, inject } from '@angular/core';

import { Catalog } from '../state/catalog';
import { Layout } from '../state/layout';
import { isWeb } from '../state/link';
import { Session } from '../state/session';
import { Files } from './files';

const MOST_LINES = 200;

/** Lists the scenarios, with a search. */
@Component({
  selector: 'app-browse',
  imports: [DecimalPipe, Files],
  templateUrl: './browse.html',
})
export class Browse {
  /** All scenarios. */
  protected readonly catalog = inject(Catalog);
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The arrangement of the sides. */
  protected readonly layout = inject(Layout);
  /** The first scenarios that match. More would only make the page slow. */
  protected readonly lines = computed(() => this.catalog.found().slice(0, MOST_LINES));
  /** Whether files are opened and downloaded. */
  protected readonly isWeb = isWeb;
  /** What the games are called above the list. */
  protected readonly games = computed(() => [
    { name: 'All', game: null },
    ...this.catalog.games().map((game) => ({ name: game, game })),
  ]);
  /** What the search says before somebody types. */
  protected readonly hint = computed(() => {
    const count = this.catalog.all().length;
    return `Search ${count.toLocaleString('en')} ${count === 1 ? 'scenario' : 'scenarios'}`;
  });
}
