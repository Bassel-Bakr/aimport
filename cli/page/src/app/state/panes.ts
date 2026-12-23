// What is open on the page.

import { Service, signal } from '@angular/core';

import type { State } from '../core/report';
import { isWeb } from './link';

/** A column of the page. In a narrow window, not all of them are there at once. */
export type Place = 'list' | 'stage' | 'report';

/** A page of the panel on the right. */
export type Tab = 'report' | 'numbers' | 'playing';

/** Knows which parts of the page somebody looks at. */
@Service()
export class Panes {
  /** The column that a narrow window shows. */
  readonly place = signal<Place>(isWeb ? 'stage' : 'list');
  /** The open page of the panel on the right. */
  readonly tab = signal<Tab>('report');
  /** The groups of the report that are shown. */
  readonly states = signal<ReadonlySet<State>>(new Set<State>(['left', 'close']));
  /** Whether the help covers the page. */
  readonly isHelp = signal(false);

  /** Shows or hides a group of the report. */
  toggle(state: State): void {
    const states = new Set(this.states());
    if (!states.delete(state)) states.add(state);
    this.states.set(states);
  }

  /** Shows the last runs. */
  showRuns(): void {
    this.tab.set('playing');
    this.place.set('report');
  }
}
