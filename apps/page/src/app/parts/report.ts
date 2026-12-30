// The report of the conversion.

import { DecimalPipe } from '@angular/common';
import { Component, computed, inject } from '@angular/core';

import { WORDS } from '../core/choices';
import { LOOKS } from '../core/looks';
import { ORDER, partsOf, read } from '../core/report';
import { Panes } from '../state/panes';
import { Session } from '../state/session';
import { Names } from './names';

const MOST_TEXTS = 4;
const FIRST_TEXTS = 3;

/** Marks names that are all settings. */
const mark = (names: string): string => `\`${names.replaceAll(', ', '`, `')}\``;

/** Shows how the conversion works where it had to go another way, and what it lost, in groups that somebody can show and hide. */
@Component({
  selector: 'app-report',
  imports: [DecimalPipe, Names],
  templateUrl: './report.html',
})
export class Report {
  /** The scenario that is shown. */
  protected readonly session = inject(Session);
  /** What is open. */
  protected readonly panes = inject(Panes);
  /** What somebody can choose for the conversion, with the words for it. */
  protected readonly offers = computed(() =>
    (this.session.pair()?.offers ?? []).flatMap((offer) => {
      const words = WORDS[offer.key];
      return words ? [{ ...offer, words }] : [];
    }),
  );
  /** How the conversion does what its game does in another way. */
  protected readonly notes = computed(() =>
    (this.session.pair()?.notes ?? []).map((note) => ({ ...note, parts: partsOf(note) })),
  );
  /** Everything in the report. Long lists of reasons are split. */
  private readonly all = computed(() =>
    read(this.session.pair()?.report ?? '').map((remark) => {
      const count = remark.texts.length > MOST_TEXTS ? FIRST_TEXTS : MOST_TEXTS;
      const { texts, state, name } = remark;
      return {
        ...remark,
        look: LOOKS[state],
        title: mark(name),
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
