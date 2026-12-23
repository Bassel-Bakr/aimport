// The list of scenarios.

import { Component, computed, inject } from '@angular/core';

import { Catalog } from '../state/catalog';
import { isWeb } from '../state/link';
import { Session } from '../state/session';
import { Help } from './help';

const MOST_LINES = 200;

/** Lists the scenarios, with a search. */
@Component({
  selector: 'app-browse',
  imports: [Help],
  templateUrl: './browse.html',
  host: { '(dragover)': 'allow($event)', '(drop)': 'drop($event)' },
})
export class Browse {
  /** All scenarios. */
  protected readonly catalog = inject(Catalog);
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The first scenarios that match. More would only make the page slow. */
  protected readonly lines = computed(() => this.catalog.found().slice(0, MOST_LINES));
  /** Whether files are opened and downloaded. */
  protected readonly isWeb = isWeb;
  /** What the games are called above the list. */
  protected readonly games = computed(() => [
    { name: 'All', game: null },
    ...this.catalog.games().map((game) => ({ name: game, game })),
  ]);

  /** Opens files. */
  protected open(files: FileList | null | undefined): void {
    if (files?.length) void this.session.open([...files]);
  }

  /** Lets files be dropped here. */
  protected allow(event: DragEvent): void {
    if (isWeb) event.preventDefault();
  }

  /** Opens dropped files. */
  protected drop(event: DragEvent): void {
    this.allow(event);
    if (isWeb) this.open(event.dataTransfer?.files);
  }
}
