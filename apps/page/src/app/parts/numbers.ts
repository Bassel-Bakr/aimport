// The numbers of both versions.

import { Component, computed, inject } from '@angular/core';

import { bars } from '../core/bars';
import { type Range, measure } from '../core/measure';
import { Session } from '../state/session';

/** Returns a range as text. */
const show = (range: Range | null): string =>
  range ? `${range.map((end) => end.toFixed(1)).join(' to ')} m` : 'no bots';

/** Shows how the bots of both versions move, as bars. */
@Component({
  selector: 'app-numbers',
  templateUrl: './numbers.html',
})
export class Numbers {
  /** The scenario that is shown. */
  private readonly session = inject(Session);
  /** What is measured, with a line for each version. */
  protected readonly rows = computed(() => {
    const pair = this.session.pair();
    if (!pair) return [];
    const all = pair.scenes.map(measure);
    const speeds = all.map(({ speed }): Range | null => (speed === null ? null : [0, speed]));
    const fars = all.map(({ far }) => far);
    const highs = all.map(({ high }) => high);
    const rows = [
      {
        name: 'Mean speed',
        bars: bars(speeds, true),
        texts: all.map(({ speed }) => (speed === null ? 'no bots' : `${speed.toFixed(1)} m/s`)),
      },
      { name: 'Distance from the player', bars: bars(fars, false), texts: fars.map(show) },
      { name: 'Height above the eyes', bars: bars(highs, false), texts: highs.map(show) },
    ];
    return rows.map(({ name, bars: both, texts }) => ({
      name,
      lines: pair.games.map((game, side) => ({ game, bar: both[side], text: texts[side] })),
    }));
  });
}
