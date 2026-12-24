// Everything for somebody who plays a version.

import { Component, computed, inject } from '@angular/core';

import type { Count, Mouse } from '../core/run';
import { Session } from '../state/session';

const ROWS: [string, (count: Count) => string][] = [
  ['Kills', ({ kills }) => String(kills)],
  ['Accuracy', ({ hits, shots }) => (shots ? `${((100 * hits) / shots).toFixed(1)}%` : 'no shots')],
  ['Damage', ({ damage }) => String(Math.round(damage))],
  ['Time', ({ time }) => `${time.toFixed(1)} s`],
  ['Deaths', ({ deaths }) => String(deaths)],
];

/** A setting of the mouse. */
interface Setting {
  /** Its key. */
  key: keyof Mouse;
  /** Its name. */
  name: string;
  /** Its lowest value. */
  min: number;
  /** Its highest value. */
  max: number;
  /** Its smallest step. */
  step: number;
}

/** Changes the mouse, compares the last runs, and lists the keys. */
@Component({
  selector: 'app-playing',
  templateUrl: './playing.html',
})
export class Playing {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The settings of the mouse. */
  protected readonly settings: Setting[] = [
    { key: 'dpi', name: 'DPI', min: 50, max: 50000, step: 50 },
    { key: 'cm', name: 'cm/360', min: 1, max: 500, step: 0.1 },
    { key: 'field', name: 'FOV', min: 40, max: 150, step: 1 },
  ];
  /** What the keys do. */
  protected readonly keys = [
    { keys: ['W', 'A', 'S', 'D'], what: 'move the camera' },
    { keys: ['Q', 'E'], what: 'move it down and up' },
    { keys: ['Shift'], what: 'move it faster' },
    { keys: ['Space'], what: 'stop the time, or go on' },
  ];
  /** The game of each version. */
  protected readonly games = computed(() => {
    const games = this.session.pair()?.games ?? [];
    return this.session.converts() ? games : games.slice(0, 1);
  });
  /** The rows about the last runs, or nothing before the first one. */
  protected readonly rows = computed(() => {
    const results = this.session.results().slice(0, this.games().length);
    if (!results.some(Boolean)) return [];
    return ROWS.map(([name, show]) => ({
      name,
      cells: results.map((count) => (count ? show(count) : 'not played')),
    }));
  });
}
