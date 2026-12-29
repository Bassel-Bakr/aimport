// Everything for somebody who plays a version.

import { Component, computed, inject } from '@angular/core';

import type { Count, Mouse } from '../core/run';
import { RESULTS } from '../core/tally';
import { isWeb } from '../state/link';
import { Session } from '../state/session';
import { Game } from './game';
import { Wheel } from './wheel';

const ROWS: [string, (count: Count) => string][] = [
  ['Kills', ({ kills }) => String(kills)],
  ['Accuracy', ({ hits, shots }) => (shots ? `${((100 * hits) / shots).toFixed(1)}%` : 'no shots')],
  ['Damage', ({ damage }) => String(Math.round(damage))],
  ['Time', ({ time }) => `${time.toFixed(1)} s`],
  ['Deaths', ({ deaths }) => String(deaths)],
  ['Score', ({ score }) => (score === null ? 'not counted' : String(Math.trunc(score)))],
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
  imports: [Game, Wheel],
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
  /** What the keys do in a run. */
  protected readonly held = [
    { keys: ['W', 'A', 'S', 'D'], what: 'move' },
    { keys: ['Space'], what: 'jump' },
    { keys: ['C'], what: 'crouch' },
    { keys: ['T'], what: 'camera behind you and back, only in Aimbeast' },
    { keys: ['Shift', 'E', 'Q', 'V'], what: 'abilities one to four, and Shift blinks in Aimbeast' },
    { keys: ['R'], what: 'reload, only in KovaaKs' },
    { keys: ['1', '…', '8'], what: 'take another weapon, only in KovaaKs' },
    { keys: ['X'], what: 'let the weapon help to aim, only in KovaaKs' },
    { keys: ['Esc'], what: 'end the run' },
  ];
  /** What nobody plays yet of each version, if there is anything. */
  protected readonly gaps = computed(() => {
    const scenes = this.session.pair()?.scenes ?? [];
    const gaps = scenes.map(({ unplayed }, side) => ({ side, unplayed }));
    return gaps.filter(({ unplayed }) => unplayed.length);
  });
  /** The game of each version. */
  protected readonly games = this.session.games;
  /** Whether somebody can show the installed game, which the program finds by itself. */
  protected readonly offersGame = computed(() => isWeb && this.games().includes('KovaaKs'));
  /** The rows about the last runs, or nothing before the first one. */
  protected readonly rows = computed(() => {
    const results = this.session.results().slice(0, this.games().length);
    if (!results.some(Boolean)) return [];
    return ROWS.map(([name, show]) => {
      const shows = this.games().map((game) => (game === 'KovaaKs' ? RESULTS[name] : null) ?? show);
      return {
        name,
        cells: results.map((count, side) => (count ? shows[side](count) : 'not played')),
      };
    });
  });
}
