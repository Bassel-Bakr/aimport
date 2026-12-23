// The numbers and the report under the pictures.

import { Component, computed, inject } from '@angular/core';

import { measure } from '../core/measure';
import { read } from '../core/report';
import type { Count } from '../core/run';
import { Session } from '../state/session';

const ICONS = {
  'Not converted': 'icon-[lucide--circle-x] text-destructive',
  Approximated: 'icon-[lucide--triangle-alert] text-amber-400',
  Converted: 'icon-[lucide--circle-check] text-emerald-400',
};
const ROWS: [string, (count: Count) => string][] = [
  ['Kills', ({ kills }) => String(kills)],
  ['Accuracy', ({ hits, shots }) => (shots ? `${((100 * hits) / shots).toFixed(1)}%` : 'no shots')],
  ['Damage', ({ damage }) => String(Math.round(damage))],
  ['Time', ({ time }) => `${time.toFixed(1)} s`],
  ['Deaths', ({ deaths }) => String(deaths)],
];

/** A table that compares both versions. */
interface Table {
  /** What it is about. */
  title: string;
  /** Its rows, each with a name and a cell for each version. */
  rows: { name: string; cells: string[] }[];
}

/** Compares both versions, and shows what the conversion lost. */
@Component({
  selector: 'app-results',
  templateUrl: './results.html',
})
export class Results {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** The report, with what is lost first. */
  protected readonly parts = computed(() =>
    read(this.session.pair()?.report ?? '').map((part) => ({ ...part, icon: ICONS[part.name] })),
  );
  /** How the bots move. */
  private readonly moves = computed((): Table[] => {
    const measures = this.session.pair()?.scenes.map(measure);
    if (!measures) return [];
    const rows = [
      { name: 'Mean speed', cells: measures.map(({ speed }) => speed) },
      { name: 'Distance from the player', cells: measures.map(({ far }) => far) },
      { name: 'Height above the eyes', cells: measures.map(({ high }) => high) },
    ];
    return [{ title: 'Bots', rows }];
  });
  /** The last runs. */
  private readonly runs = computed((): Table[] => {
    const results = this.session.results();
    if (!results.some(Boolean)) return [];
    const rows = ROWS.map(([name, show]) => ({
      name,
      cells: results.map((count) => (count ? show(count) : 'not played')),
    }));
    return [{ title: 'Your last runs', rows }];
  });
  /** All tables. */
  protected readonly tables = computed(() => [...this.runs(), ...this.moves()]);
}
