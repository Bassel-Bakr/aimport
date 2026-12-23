// The help.

import {
  Component,
  type ElementRef,
  Injector,
  afterNextRender,
  computed,
  inject,
  output,
  signal,
  viewChild,
} from '@angular/core';

import { type Result, count, find } from '../core/features';
import { LOOKS } from '../core/looks';
import { ABOUT, ENDS, INTRO, SECTIONS } from '../core/pages.gen';

const RESULTS: Result[] = ['same', 'close', 'searched', 'left'];

/** Shows the text about the app and the tables of features in place of everything else. */
@Component({
  selector: 'app-help',
  templateUrl: './help.html',
  host: { '(document:keydown.escape)': '$event.stopPropagation(); closed.emit()' },
})
export class Help {
  /** Says that somebody wants to go back. */
  readonly closed = output();
  /** Everything that waits for the next picture. */
  private readonly injector = inject(Injector);
  /** The part that scrolls. */
  private readonly text = viewChild.required<ElementRef<HTMLElement>>('text');
  /** The text about the app. */
  protected readonly about = ABOUT;
  /** What stands above the tables. */
  protected readonly intro = INTRO;
  /** What stands below them. */
  protected readonly ends = ENDS;
  /** How results look. */
  protected readonly looks = LOOKS;
  /** The names of the games, in the order of the tables. */
  protected readonly games = ['KovaaKs', 'Aimbeast'];
  /** The games that an original can come from. */
  protected readonly sides = [0, 1] as const;
  /** Whether the tables are shown and not the text about the app. */
  protected readonly isTable = signal(false);
  /** The game of the original. */
  protected readonly from = signal<0 | 1>(0);
  /** The only result that is shown, or nothing for all. */
  protected readonly only = signal<Result | null>(null);
  /** What somebody typed. */
  protected readonly words = signal('');
  /** Whether everything is shown. */
  protected readonly isAll = computed(() => !this.only() && !this.words().trim());
  /** The tables with the rows that somebody wants to see. */
  protected readonly sections = computed(() =>
    find(SECTIONS, { from: this.from(), only: this.only(), words: this.words() }),
  );
  /** Whether no row is left. */
  protected readonly isEmpty = computed(() =>
    this.sections().every(({ features }) => !features.length),
  );
  /** The results with their counts. */
  protected readonly results = computed(() => {
    const counts = count(SECTIONS, this.from());
    return RESULTS.map((result) => ({ result, look: LOOKS[result], count: counts[result] }));
  });

  /** Opens a page at its top, or at one of its parts. */
  protected open(isTable: boolean, part?: string): void {
    this.isTable.set(isTable);
    const go = () => {
      const { nativeElement } = this.text();
      const parts = [...nativeElement.querySelectorAll<HTMLElement>('[data-part]')];
      const place = parts.find(({ dataset }) => dataset['part'] === part);
      if (place) place.scrollIntoView();
      else nativeElement.scrollTop = 0;
    };
    afterNextRender(go, { injector: this.injector });
  }
}
