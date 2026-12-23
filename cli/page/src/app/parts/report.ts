// The report of the conversion.

import { DecimalPipe } from '@angular/common';
import { Component, computed, inject } from '@angular/core';

import { LOOKS } from '../core/looks';
import { ORDER, read } from '../core/report';
import { Panes } from '../state/panes';
import { Session } from '../state/session';

const MOST_TEXTS = 4;
const FIRST_TEXTS = 3;

/** Shows what the conversion lost, in groups that somebody can show and hide. */
@Component({
  selector: 'app-report',
  imports: [DecimalPipe],
  templateUrl: './report.html',
})
export class Report {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** Everything in the report. Long lists of reasons are split. */
  private readonly all = computed(() =>
    read(this.session.pair()?.report ?? '').map((remark) => {
      const count = remark.texts.length > MOST_TEXTS ? FIRST_TEXTS : MOST_TEXTS;
      const { texts, state } = remark;
      return {
        ...remark,
        look: LOOKS[state],
        first: texts.slice(0, count),
        rest: texts.slice(count),
      };
    }),
  );
  /** The groups with their counts. */
  protected readonly groups = computed(() =>
    ORDER.map((state) => ({
      state,
      look: LOOKS[state],
      count: this.all().filter((remark) => remark.state === state).length,
    })),
  );
  /** What is in the groups that are shown. */
  protected readonly remarks = computed(() =>
    this.all().filter(({ state }) => this.panes.states().has(state)),
  );
}
