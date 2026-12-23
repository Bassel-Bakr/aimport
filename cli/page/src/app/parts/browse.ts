// The list of scenarios.

import { Component, computed, inject } from '@angular/core';

import { Catalog } from '../state/catalog';
import { Session } from '../state/session';

const MOST_LINES = 200;

/** Lists the scenarios, with a search. */
@Component({
  selector: 'app-browse',
  templateUrl: './browse.html',
})
export class Browse {
  /** All scenarios. */
  protected readonly catalog = inject(Catalog);
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The first scenarios that match. More would only make the page slow. */
  protected readonly lines = computed(() => this.catalog.found().slice(0, MOST_LINES));
  /** What the games are called above the list. */
  protected readonly games = computed(() => [
    { name: 'All', game: null },
    ...this.catalog.games().map((game) => ({ name: game, game })),
  ]);
}
