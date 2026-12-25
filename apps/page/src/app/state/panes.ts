// What is open on the page.

import { Service, signal } from '@angular/core';

import { GROUPS } from '../core/pages.gen';
import type { State } from '../core/report';
import { byPlace, placeOf } from '../core/settings';
import { isWeb } from './link';

/** All settings that the help knows. */
export const KNOWN = byPlace(GROUPS);

/** A half of the page: the list, or the pictures with what is about them. A phone shows one of them. */
export type Place = 'list' | 'stage';

/** A page of the panel on the right. */
export type Tab = 'report' | 'numbers' | 'playing' | 'score' | 'similar';

/** Knows which parts of the page somebody looks at. */
@Service()
export class Panes {
  /** The half that a phone shows. */
  readonly place = signal<Place>(isWeb ? 'stage' : 'list');
  /** The open page of the panel on the right. */
  readonly tab = signal<Tab>('report');
  /** How often the last runs were shown. */
  readonly runs = signal(0);
  /** The groups of the report that are shown. */
  readonly states = signal<ReadonlySet<State>>(new Set<State>(['left', 'close']));
  /** Whether somebody chooses how to export a movement. */
  readonly isExport = signal(false);
  /** Whether somebody adds a shape, edits the chosen one or replaces the chosen wall with one, or nothing. */
  readonly shape = signal<'add' | 'edit' | 'bring' | 'replace' | null>(null);
  /** Whether the help covers the page. */
  readonly isHelp = signal(false);
  /** The place of the setting that the address names, or nothing. */
  readonly setting = signal<string | null>(null);
  /** Whether the help was open before the address named a setting. */
  private wasHelp = false;

  /** Opens the setting that the address names, or what was open before it. */
  follow(): void {
    const old = this.setting();
    const setting = placeOf(location.hash, KNOWN);
    if (!old) this.wasHelp = this.isHelp();
    this.setting.set(setting);
    this.isHelp.set(!!setting || this.wasHelp);
  }

  /** Takes the setting out of the address. */
  leave(): void {
    if (this.setting()) history.replaceState(null, '', location.pathname + location.search);
    this.setting.set(null);
  }

  /** Opens or closes the help. */
  showHelp(isHelp: boolean): void {
    this.leave();
    this.isHelp.set(isHelp);
  }

  /** Shows or hides a group of the report. */
  toggle(state: State): void {
    const states = new Set(this.states());
    if (!states.delete(state)) states.add(state);
    this.states.set(states);
  }

  /** Shows the last runs. */
  showRuns(): void {
    this.tab.set('playing');
    this.place.set('stage');
    this.runs.update((count) => count + 1);
  }
}
