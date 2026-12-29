// What is open on the page.

import { Service, signal } from '@angular/core';

import { type Page, pageOf, pathOf } from '../core/address';
import { GROUPS } from '../core/pages.gen';
import type { State } from '../core/report';
import { addressOf, byPlace, placeOf } from '../core/settings';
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
  /** The page of the help that somebody chose last. */
  readonly page = signal<Page>('about');

  /** Opens what the address names: a setting, a page of the help, or the app. */
  follow(): void {
    const page = pageOf(location.pathname);
    this.setting.set(placeOf(location.hash, KNOWN));
    this.isHelp.set(!!page || !!this.setting());
    if (page) this.page.set(page);
  }

  /** Returns the address of a setting. */
  linkOf(place: string): string {
    return pathOf(location.pathname, 'settings') + location.search + addressOf(place);
  }

  /** Puts a setting into the address that somebody clicked on its own page, so that nothing has to move. */
  mark(event: MouseEvent, place: string): void {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    history.pushState(null, '', this.linkOf(place));
    this.follow();
  }

  /** Opens a page of the help, or closes the help. The address changes without loading the page again, so that nothing is lost. */
  show(page: Page | null): void {
    const { pathname, hash, search } = location;
    const path = pathOf(pathname, page);
    if (path !== pathname || hash) history.pushState(null, '', path + search);
    this.follow();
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
